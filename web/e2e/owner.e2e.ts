// The owner's test script (docs/product/spec/SPEC.md, "First build: Alpha local (macOS)"), driven through
// the website. Each step is soft: it records pass or fail with evidence and the run goes on, so
// one failure does not hide the rest. `cargo xtask e2e` turns results.json into the table.
import { test, expect, type Page } from "@playwright/test";
import * as fs from "node:fs";
import * as path from "node:path";
import { execFileSync, spawn } from "node:child_process";
import type { Snapshot } from "../src/gen/Snapshot";
import type { AuditEvent } from "../src/gen/AuditEvent";

const dir = process.env.E2E_DIR ?? "/tmp/muster-e2e";
const agents = path.join(dir, "agents");
const shots = path.join(dir, "shots");
const testerPid = Number(process.env.E2E_TESTER_PID ?? 0);
const expectedWorkers = ["app-worker", "coder", "reviewer", "tester"];

type Result = { step: string; ok: boolean; kind: string; evidence: string };
const results: Result[] = [];
const consoleErrors: string[] = [];

fs.mkdirSync(shots, { recursive: true });

async function step(page: Page, name: string, kind: string, fn: () => Promise<string>) {
  const t0 = Date.now();
  try {
    const evidence = await fn();
    results.push({ step: name, ok: true, kind, evidence: `${evidence} (${((Date.now() - t0) / 1000).toFixed(1)} s)` });
  } catch (e) {
    const shot = `fail-${results.length + 1}.png`;
    await page.screenshot({ path: path.join(shots, shot), fullPage: true }).catch(() => {});
    results.push({ step: name, ok: false, kind, evidence: `${String(e).split("\n")[0].slice(0, 200)} (see shots/${shot})` });
  }
}

async function shot(page: Page, name: string) {
  await page.screenshot({ path: path.join(shots, `${name}.png`), fullPage: true });
  return `shots/${name}.png`;
}

async function snapshot(page: Page): Promise<Snapshot> {
  return (await page.request.get("/api/snapshot")).json();
}

async function audit(page: Page): Promise<AuditEvent[]> {
  return (await page.request.get("/api/audit")).json();
}

async function until<T>(what: string, ms: number, f: () => Promise<T | undefined | null | false>): Promise<T> {
  const end = Date.now() + ms;
  for (;;) {
    const v = await f();
    if (v) return v;
    if (Date.now() > end) throw new Error(`timed out: ${what}`);
    await new Promise((r) => setTimeout(r, 300));
  }
}

function lines(file: string): string[] {
  try {
    return fs.readFileSync(file, "utf8").split("\n").filter(Boolean);
  } catch {
    return [];
  }
}

const FORBIDDEN = /\b(machines?|runners?|nodes?|jobs?|orchestrator|merge requests?|wire log)\b/i;
async function vocabulary(page: Page) {
  const text = await page.locator("body").innerText();
  const bad = text.match(FORBIDDEN);
  if (bad) throw new Error(`word not in the vocabulary: "${bad[0]}"`);
}

test("owner test script", async ({ page }) => {
  page.on("console", (m) => {
    if (m.type() === "error") consoleErrors.push(`${page.url()}: ${m.text()}`);
  });
  page.on("pageerror", (e) => consoleErrors.push(`${page.url()}: ${e.message}`));

  await step(page, "1. Landing page renders", "real UI", async () => {
    await page.goto("/");
    await expect(page.getByText("Continue with GitHub")).toBeVisible();
    await vocabulary(page);
    return await shot(page, "01-landing");
  });

  await step(page, "2. Continue with GitHub, repository chosen", "fake forge (no GitHub)", async () => {
    await page.getByText("Continue with GitHub").click();
    await expect(page.getByRole("heading", { name: "Home" })).toBeVisible();
    const s = await snapshot(page);
    if (!s.repository) throw new Error("no repository");
    return `signed in, repository ${s.repository}; ${await shot(page, "02-home")}`;
  });

  let t0 = Date.now();
  await step(page, "3. Workers pair: confirm the code on the website", "real workers, 3 in a pty + 1 from the app", async () => {
    t0 = Date.now();
    let first = 0;
    const matched: string[] = [];
    await until("4 workers paired", 120_000, async () => {
      // Confirm a code only once the worker's terminal shows the same one, like the owner does.
      // The app's worker has no terminal: its code is confirmed as shown.
      for (const p of (await snapshot(page)).pairings) {
        const tty = path.join(dir, "logs", `${p.name}.tty`);
        if (fs.existsSync(tty)) {
          if (!fs.readFileSync(tty, "utf8").includes(p.code)) continue;
          if (!matched.includes(p.name)) matched.push(p.name);
        }
        const card = page.locator(".card").filter({ hasText: `${p.name} in ` }).last();
        await card.getByRole("button", { name: "Yes, same code" }).click().catch(() => {});
      }
      const s = await snapshot(page);
      const on = s.workers.filter((w) => w.state !== "offline");
      if (on.length && !first) first = Date.now() - t0;
      return on.length >= 4;
    });
    const names = (await snapshot(page)).workers.map((w) => w.name).sort();
    if (names.join() !== expectedWorkers.join()) throw new Error(`workers: ${names.join(", ")}`);
    return `${names.join(", ")}; codes match the terminal for ${matched.sort().join(", ")}; first visible after ${(first / 1000).toFixed(1)} s`;
  });

  await step(page, "4. Workers page: cards and status words", "real UI", async () => {
    await page.goto("/workers");
    for (const n of expectedWorkers) await expect(page.getByText(n, { exact: true }).first()).toBeVisible();
    await vocabulary(page);
    return await shot(page, "04-workers");
  });

  await step(page, "5. Ask the communicator for a feature, a review and a test; approve the plan", "fake communicator (scripted claude -p)", async () => {
    await page.goto("/");
    const input = page.getByLabel("Ask the communicator");
    await input.fill(`plan e2e log=${agents}`);
    await input.press("Enter");
    const approve = page.getByRole("button", { name: "Approve and run" });
    await approve.waitFor({ timeout: 60_000 });
    const s = await shot(page, "05-plan");
    await approve.click();
    await until("3 tasks", 30_000, async () => (await snapshot(page)).tasks.filter((t) => t.plan).length >= 3);
    return s;
  });

  await step(page, "6. Three workers on their own branches at once", "fake agents", async () => {
    const s = await snapshot(page);
    const planned = s.tasks.filter((t) => t.plan);
    const branches = new Set(planned.map((t) => t.branch));
    const workers = new Set(planned.map((t) => t.worker));
    if (branches.size !== planned.length || workers.size !== planned.length) throw new Error("tasks share a branch or a worker");
    const live = s.sessions.filter((x) => planned.some((t) => t.id === x.task));
    return `${planned.length} tasks, ${branches.size} branches, ${live.length} sessions: ${[...branches].join(", ")}`;
  });

  await step(page, "7. Approve a permission request", "fake agent asks (PermissionRequest hook)", async () => {
    await page.goto("/");
    const approve = page.getByRole("button", { name: "Approve", exact: true });
    await approve.first().waitFor({ timeout: 60_000 });
    const s = await shot(page, "07-needs-you");
    await approve.first().click();
    await until("approval decided", 20_000, async () => (await snapshot(page)).approvals.every((a) => a.state !== "open"));
    return s;
  });

  await step(page, "8. One pull request per task", "fake forge", async () => {
    const s = await until("3 pull requests", 90_000, async () => {
      const s = await snapshot(page);
      const planned = s.tasks.filter((t) => t.plan);
      return planned.length >= 3 && planned.every((t) => t.pull_request) ? s : null;
    });
    return s.tasks.filter((t) => t.plan).map((t) => `${t.title} #${t.pull_request?.number}`).join(", ");
  });

  await step(page, "9. Worker to worker: reviewer reviews coder's work", "fake agents, real relay and audit", async () => {
    const said = await until("both peer messages", 60_000, async () => {
      const a = (await audit(page)).filter((e) => e.action === "peer.say");
      const from = (e: AuditEvent, w: string) => e.actor === w || e.actor.startsWith(`${w}/`);
      return a.some((e) => from(e, "coder") && e.target === "reviewer") && a.some((e) => from(e, "reviewer") && e.target === "coder") ? a : null;
    });
    await until("APPROVE typed into coder", 20_000, async () => lines(path.join(agents, "coder", "typed.jsonl")).some((l) => l.includes("APPROVE")));
    const s = await snapshot(page);
    const short = s.tasks.find((t) => t.title === "Message from coder");
    if (!short) throw new Error("reviewer got no session for the message");
    await page.goto("/");
    // The graph names the forge it really uses (the fake one here, never "GitHub").
    await expect(page.getByRole("img", { name: /Graph/ })).toContainText("the local forge");
    return `${said.length} peer.say in the audit log; reviewer woke for "${short.title}"; ${await shot(page, "09-graph")}`;
  });

  await step(page, "10. A push to main is refused", "real git push with the coder task's own secret, real Git proxy", async () => {
    // Agents never hold the push URL (only the worker does), so push as the task would, with
    // its secret from the broker's database, from a fresh clone.
    const s = await snapshot(page);
    const coder = s.tasks.find((t) => t.title.startsWith("coder"));
    if (!coder) throw new Error("no coder task");
    const db = path.join(dir, "data", "broker.db");
    const secret = execFileSync("sqlite3", [db, `select id from records where kind='secret' and json_extract(body,'$.task')='${coder.id}'`]).toString().trim();
    if (!secret) throw new Error("no secret for the coder task");
    const url = `${process.env.MUSTER_URL}/git/${secret}/repo.git`;
    const clone = path.join(dir, "push-main");
    const git = (...a: string[]) => execFileSync("git", a, { cwd: clone, stdio: "pipe" }).toString();
    execFileSync("git", ["clone", "-q", url, clone], { stdio: "pipe" });
    git("-c", "user.name=e2e", "-c", "user.email=e2e@example.invalid", "commit", "-q", "--allow-empty", "-m", "try main");
    let code = 0;
    try {
      git("push", "-q", "origin", "HEAD:refs/heads/main");
    } catch (e) {
      code = (e as { status?: number }).status ?? 1;
    }
    if (code === 0) throw new Error("the push to main succeeded");
    // The audit log is written in batches: give it a moment.
    const refused = await until("git.push.refused in the audit log", 10_000, async () => {
      const r = (await audit(page)).filter((e) => e.action === "git.push.refused");
      return r.length ? r : null;
    });
    return `git push exit ${code}; audit: ${refused[0].action} rule ${refused[0].rule}`;
  });

  await step(page, "11. Watch a session's live screen and take control", "fake agent in a real pty", async () => {
    const s = await snapshot(page);
    const coder = s.tasks.find((t) => t.title.startsWith("coder"));
    if (!coder) throw new Error("no coder task");
    await page.goto(`/tasks/${coder.id}`);
    await page.getByRole("tab", { name: "Screen" }).click();
    await page.getByRole("button", { name: "Take control" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Take control" }).click();
    await page.getByRole("button", { name: "Give back" }).waitFor();
    await page.locator(".xterm").click();
    await page.keyboard.type("hello-e2e");
    await page.keyboard.press("Enter");
    await until("typed line reached the agent", 20_000, async () => lines(path.join(agents, "coder", "typed.jsonl")).some((l) => l.includes("hello-e2e")));
    const sh = await shot(page, "11-take-control");
    await page.getByRole("button", { name: "Give back" }).click();
    const recorded = (await audit(page)).some((e) => e.action.startsWith("session.control"));
    if (!recorded) throw new Error("taking control is not in the audit log");
    return `typed line reached the agent, control recorded; ${sh}`;
  });

  await step(page, "11c. `muster attach` in a terminal: watch, take control, type, detach", "real CLI in a pty (script), fake agent", async () => {
    const s = await snapshot(page);
    const coder = s.tasks.find((t) => t.title.startsWith("coder"));
    const session = s.sessions.find((x) => x.task === coder?.id && x.state !== "ended");
    if (!session) throw new Error("no live coder session");
    const tty = path.join(dir, "logs", "attach.tty");
    const muster = process.env.MUSTER_BIN ?? "muster";
    // script needs an anonymous pipe as its keyboard (macOS treats Node's socket and a FIFO
    // alike and refuses both), so keys go FIFO -> cat -> pipe.
    const fifo = path.join(dir, "attach.keys");
    execFileSync("mkfifo", [fifo]);
    // Its output goes to a file too: script refuses sockets on either side.
    const out = path.join(dir, "logs", "attach.out");
    const p = spawn("sh", ["-c", 'cat "$3" | script -q -F "$0" "$1" attach "$2" > "$4" 2>&1', tty, muster, session.id, fifo, out], { stdio: "ignore" });
    const keys = fs.openSync(fifo, "w");
    const type = (t: string) => fs.writeSync(keys, t);
    const screen = () => (fs.existsSync(tty) ? fs.readFileSync(tty, "utf8") : "");
    const typed = () => lines(path.join(agents, "coder", "typed.jsonl")).filter((l) => l.includes("from-attach")).length;
    try {
      await until("the session's screen in the terminal", 15_000, async () => screen().includes("fake agent ready"));
      type("from-watching\r");
      await new Promise((r) => setTimeout(r, 500));
      if (lines(path.join(agents, "coder", "typed.jsonl")).some((l) => l.includes("from-watching"))) throw new Error("typing reached the agent without control");
      type("\x1d");
      await until("the menu", 5_000, async () => screen().includes("c take control"));
      type("c");
      await until("the confirmation", 5_000, async () => screen().includes("recorded in the audit log"));
      type("y");
      await until("control in the audit log", 10_000, async () => (await audit(page)).some((e) => e.action === "session.control.take" && e.detail === "from=attach"));
      type("from-attach\r");
      await until("typed line reached the agent", 10_000, async () => typed() > 0);
      type("\x1d");
      await until("the control menu", 5_000, async () => screen().includes("c give back control"));
      type("d");
      await until("detached", 10_000, async () => screen().includes(`Detached from ${session.id}`));
      await until("control given back", 10_000, async () => (await audit(page)).some((e) => e.action === "session.control.release" && e.detail === "from=attach"));
    } finally {
      fs.closeSync(keys);
      p.kill("SIGHUP");
    }
    return `${session.id}: watched, typing refused until control, line reached the agent, take and release audited (logs/attach.tty)`;
  });

  await step(page, "11b. Pause and resume a task", "fake agent, real SIGSTOP/SIGCONT on the worker", async () => {
    const t = (await snapshot(page)).tasks.find((x) => x.title === "Message from coder" && x.status === "working");
    if (!t) throw new Error("no working task to pause");
    await page.goto(`/tasks/${t.id}`);
    await page.getByRole("button", { name: "Pause" }).click();
    await expect(page.getByText("You paused this task")).toBeVisible();
    await expect(page.getByText("paused by you").first()).toBeVisible();
    const sh = await shot(page, "11b-paused");
    await page.getByRole("button", { name: "Resume" }).click();
    await until("working again", 10_000, async () => (await snapshot(page)).tasks.find((x) => x.id === t.id)?.status === "working");
    const a = await until("pause and resume in the audit log", 10_000, async () => {
      const e = (await audit(page)).filter((e) => e.target === t.id && (e.action === "task.pause" || e.action === "task.resume"));
      return e.length === 2 ? e : null;
    });
    return `${t.id}: ${a.map((e) => e.action).join(", ")}; ${sh}`;
  });

  await step(page, "12. Merge the pull requests", "fake forge (real git merge)", async () => {
    const s = await snapshot(page);
    const ready = s.tasks.filter((t) => t.plan && t.pull_request);
    for (const t of ready) {
      await page.goto(`/tasks/${t.id}`);
      await page.getByRole("tab", { name: "Changes" }).click();
      await page.getByRole("button", { name: /Merge pull request/ }).click();
      await until(`${t.title} merged`, 30_000, async () => (await snapshot(page)).tasks.find((x) => x.id === t.id)?.status === "merged");
    }
    // Merged is done: none of its sessions is still live.
    const after = await until("merged tasks' sessions ended", 15_000, async () => {
      const s = await snapshot(page);
      const live = s.sessions.filter((x) => ready.some((t) => t.id === x.task) && x.state !== "ended");
      return live.length === 0 ? s : null;
    });
    const ended = after.sessions.filter((x) => ready.some((t) => t.id === x.task)).length;
    return `${ready.length} merged, their ${ended} sessions ended; ${await shot(page, "12-merged")}`;
  });

  await step(page, "12a. Details tab: rules, branch, pull request, sessions, audit lines", "real UI and audit", async () => {
    const s = await snapshot(page);
    const t = s.tasks.find((x) => x.title.startsWith("coder"));
    if (!t || !t.pull_request) throw new Error("no merged coder task");
    const session = s.sessions.find((x) => x.task === t.id);
    await page.goto(`/tasks/${t.id}`);
    await page.getByRole("tab", { name: "Details" }).click();
    const panel = page.getByRole("complementary", { name: "Task" });
    for (const text of ["What this task may do", t.branch, `#${t.pull_request.number}`, "feature.txt", "Check before it can say done"])
      await expect(panel.getByText(text, { exact: false }).first()).toBeVisible();
    if (session) await expect(panel.getByText(session.id).first()).toBeVisible();
    // A merged task's session is not shown as Working.
    await expect(panel.locator(".card", { hasText: "Sessions" }).getByText("Working")).toHaveCount(0);
    // Stage 2 is off in this run: the login really in use is the worker's own.
    await expect(panel.getByText("no login to lend yet")).toBeVisible();
    for (const action of ["pull_request.open", "task.merge", "git.push.refused"])
      await expect(panel.getByText(action).first()).toBeVisible();
    return `${t.id}: branch, #${t.pull_request.number}, session ${session?.id}, audit lines shown; ${await shot(page, "12a-details")}`;
  });

  await step(page, "12b. A failed task: Retry starts a new attempt on a new branch", "fake agent fails once", async () => {
    await page.goto("/");
    const input = page.getByLabel("Ask the communicator");
    await input.fill(`plan retry log=${agents}`);
    await input.press("Enter");
    await page.getByRole("button", { name: "Approve and run" }).last().click();
    const failed = await until("a failed task", 60_000, async () => (await snapshot(page)).tasks.find((t) => t.title === "app-worker: flaky.txt" && t.status === "failed"));
    await page.goto(`/tasks/${failed.id}`);
    const sh = await shot(page, "12b-failed");
    await page.getByRole("button", { name: "Retry" }).click();
    await page.waitForURL(`**/tasks/${failed.id}-2`);
    const second = await until("the retry's pull request", 60_000, async () => (await snapshot(page)).tasks.find((t) => t.id === `${failed.id}-2` && t.pull_request));
    const a = (await audit(page)).find((e) => e.action === "task.retry" && e.target === failed.id);
    if (!a) throw new Error("no task.retry in the audit log");
    return `${failed.id} failed, ${second.id} on ${second.branch} opened #${second.pull_request?.number}; audit ${a.detail}; ${sh}`;
  });

  await step(page, "13. Close a tab: the worker shows Offline, nothing hangs", "real worker process", async () => {
    if (!testerPid) throw new Error("no tester pid");
    process.kill(testerPid, "SIGHUP");
    await until("tester offline", 30_000, async () => (await snapshot(page)).workers.find((w) => w.name === "tester")?.state === "offline");
    await page.goto("/workers");
    await expect(page.getByText("Offline").first()).toBeVisible();
    await vocabulary(page);
    return await shot(page, "13-offline");
  });

  await step(page, "14. Message an offline worker with @: queued", "real relay", async () => {
    await page.goto("/");
    const input = page.getByLabel("Ask the communicator");
    await input.fill("@tester are you there?");
    await input.press("Enter");
    await until("queued message", 10_000, async () => (await snapshot(page)).messages.some((m) => m.to === "tester" && m.queued));
    return await shot(page, "14-queued");
  });

  await step(page, "15. Settings and the audit log render", "real UI", async () => {
    await page.goto("/settings");
    await page.getByRole("button", { name: "Audit log" }).click();
    await expect(page.getByText("peer.say").first()).toBeVisible();
    await vocabulary(page);
    return await shot(page, "15-audit");
  });

  await step(page, "15b. Command palette: Cmd or Ctrl and K", "real UI", async () => {
    await page.goto("/");
    // The app listens once it has signed in and drawn Home.
    await expect(page.getByRole("heading", { name: "Home" })).toBeVisible();
    await page.keyboard.press("ControlOrMeta+k");
    const pal = page.getByRole("dialog", { name: "Command palette" });
    await expect(pal).toBeVisible();
    await page.keyboard.type("reviewer");
    const sh = await shot(page, "15b-palette");
    await page.keyboard.press("Enter");
    await page.waitForURL(/\/workers\/w-/);
    await expect(pal).toHaveCount(0);
    const dark = await page.evaluate(() => !document.documentElement.classList.contains("light"));
    await page.keyboard.press("ControlOrMeta+k");
    await page.keyboard.type("theme");
    await page.keyboard.press("Enter");
    const light = await page.evaluate(() => document.documentElement.classList.contains("light"));
    if (light !== dark) throw new Error("the theme did not switch");
    await page.keyboard.press("ControlOrMeta+k");
    await page.keyboard.type("theme");
    await page.keyboard.press("Enter");
    return `opened the reviewer worker, switched the theme and back; ${sh}`;
  });

  await step(page, "16. No console errors on any page", "real UI", async () => {
    if (consoleErrors.length) throw new Error(`${consoleErrors.length}: ${consoleErrors[0]}`);
    return "none";
  });

  fs.writeFileSync(path.join(dir, "results.json"), JSON.stringify(results, null, 2));
  expect(results.filter((r) => !r.ok).map((r) => r.step)).toEqual([]);
});
