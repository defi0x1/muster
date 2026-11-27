import type { ReactNode } from "react";
import { Link, useNavigate } from "@tanstack/react-router";
import { useMe, useSnapshot, useVault } from "../api";
import type { Snapshot } from "../gen/Snapshot";
import type { Task } from "../gen/Task";
import { taskDetail, taskStatus } from "../status";
import { St, useToast } from "./common";
import { PairingCard, RunCommand } from "./AddWorker";
import { Graph } from "./Graph";
import { ChatPanel } from "./Chat";
import { TaskPanel } from "./Task";
import { needCount } from "./Shell";

/** S-04 Home. With a task id the side panel shows that task (S-06) instead of the chat. */
export function Home({ taskId }: { taskId?: string }) {
  const s = useSnapshot().data!;
  const navigate = useNavigate();
  const forge = useMe().data?.forge;
  if (!s.workers.length && !s.tasks.length)
    return (
      <div className="pad">
        <h2>Home</h2>
        <Pairings s={s} />
        {s.pairings.length ? null : (
          <div className="empty">
            <p><b>No workers yet.</b></p>
            <p>Run the command below in a terminal tab to add your first worker. The communicator hands each task to one of your workers.</p>
          </div>
        )}
        <RunCommand
          title={s.pairings.length ? "Add another worker" : "Add your first worker"}
          hint="The tab prints a code. It appears here for you to confirm."
        />
      </div>
    );
  const task = taskId ? s.tasks.find((t) => t.id === taskId) : undefined;
  const groups: [string, Task[], boolean][] = [
    ["Needs you", s.tasks.filter((t) => t.status === "needs_you" || t.status === "failed"), true],
    ["Working", s.tasks.filter((t) => t.status === "working" || t.status === "queued" || t.status === "paused"), false],
    ["Ready for review", s.tasks.filter((t) => t.status === "ready"), false],
    ["Done", s.tasks.filter((t) => t.status === "merged"), false],
    ["Stopped", s.tasks.filter((t) => t.status === "stopped"), false],
  ];
  return (
    <div className={`wb${task ? " wide" : ""}`}>
      <div className="hmain">
        <div>
          <h2>Home</h2>
          <div className="sum" role="status" aria-atomic="true">{summary(s)}</div>
        </div>
        <SignInAgain />
        <Pairings s={s} />
        <section className="tgroup">
          <div className="tgh">
            <h3>Your workers</h3>
            <span className="pill">live</span>
            <span className="grow" />
            <span className="muted s">Click a task to open it</span>
          </div>
          <div style={{ padding: 10 }}>
            <Graph
              s={s}
              forge={forge}
              onTask={(id) => void navigate({ to: "/tasks/$taskId", params: { taskId: id } })}
              onWorker={(id) => void navigate({ to: "/workers/$workerId", params: { workerId: id } })}
            />
          </div>
        </section>
        {s.tasks.length ? (
          groups.filter(([, l]) => l.length).map(([title, list, need]) => (
            <section key={title} className={`tgroup${need ? " need" : ""}`}>
              <div className="tgh">
                <h3>{title}</h3>
                <span className={`pill${need ? " warn" : ""}`}>{list.length}</span>
              </div>
              {list.map((t) => <TaskRow key={t.id} s={s} t={t} sel={t.id === taskId} />)}
            </section>
          ))
        ) : (
          <div className="empty">
            <p><b>No tasks yet.</b></p>
            <p>Ask the communicator on the right, for example: "Add a health check endpoint with a test", or "@{s.workers[0]?.name ?? "worker"} run the tests and report what fails".</p>
            <p>Each request becomes a task here.</p>
          </div>
        )}
      </div>
      {task ? <TaskPanel s={s} t={task} /> : taskId ? <aside className="wbctx"><div className="pad muted">No task {taskId}. <Link to="/">Back</Link></div></aside> : <ChatPanel s={s} />}
    </div>
  );
}

/** Workers waiting for their code to be confirmed, at the top of Home. */
function Pairings({ s }: { s: Snapshot }) {
  const toast = useToast();
  return (
    <>
      {s.pairings.map((p) => (
        <PairingCard key={p.id} p={p} onConfirmed={() => toast(`Confirmed. ${p.name} is connecting…`)} />
      ))}
    </>
  );
}

function TaskRow({ s, t, sel }: { s: Snapshot; t: Task; sel: boolean }) {
  const w = s.workers.find((x) => x.id === t.worker);
  const detail = taskDetail(t, w);
  return (
    <div className={`trow${sel ? " sel" : ""}`}>
      <div><St s={taskStatus(t, w)} /></div>
      <Link className="lnk tt" to="/tasks/$taskId" params={{ taskId: t.id }}>
        <b className="ell">{t.title}</b>
        <span className="muted s ell">{t.id}{detail ? ` · ${detail}` : ""}</span>
      </Link>
      <div className="mono s ell">{w?.name ?? "no worker yet"}</div>
    </div>
  );
}

/** Needs you: the broker's Claude login ends within a week (ADR-026). */
function SignInAgain() {
  const v = useVault().data;
  if (!v?.present || !v.sign_in_again) return null;
  const d = v.days_left ?? 0;
  return (
    <div className="note" role="alert">
      <b>Needs you: Sign in again.</b> The Claude login workers borrow {d > 0 ? `ends in ${d} ${d === 1 ? "day" : "days"}` : "has ended"}.
      Run <span className="mono">claude setup-token</span> and paste the token in <Link to="/settings">Settings</Link>.
    </div>
  );
}

function summary(s: Snapshot) {
  const need = needCount(s);
  const working = s.tasks.filter((t) => t.status === "working").length;
  const asleep = s.workers.filter((w) => w.state === "asleep").length;
  const parts: ReactNode[] = [];
  if (need) parts.push(<b key="n">{need} need{need === 1 ? "s" : ""} you</b>);
  if (working) parts.push(`${working} working`);
  if (asleep) parts.push(`${asleep} ${asleep === 1 ? "worker" : "workers"} asleep`);
  if (!parts.length) return "Nothing needs you.";
  return parts.flatMap((p, i) => (i ? [" · ", p] : [p]));
}
