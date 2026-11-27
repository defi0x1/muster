import type { Session } from "./gen/Session";
import type { Task } from "./gen/Task";
import type { Worker } from "./gen/Worker";
import type { AgentLogin } from "./gen/AgentLogin";
import type { ForgeKind } from "./gen/ForgeKind";
import type { VaultStatus } from "./gen/VaultStatus";

/** The six status words (SPEC Vocabulary). Always shown with an icon. */
export type StKind = "need" | "failed" | "working" | "ready" | "asleep" | "offline";
export const WORD: Record<StKind, string> = {
  need: "Needs you",
  failed: "Failed",
  working: "Working",
  ready: "Ready",
  asleep: "Asleep",
  offline: "Offline",
};
export type Status = { kind: StKind; word: string };
const st = (kind: StKind): Status => ({ kind, word: WORD[kind] });

export function workerStatus(w: Worker): Status {
  return st(w.state);
}

/** A task on a sleeping or offline worker shows that worker's state: it pauses, it does not fail. */
export function taskStatus(t: Task, w?: Worker): Status {
  const active = t.status === "working" || t.status === "needs_you" || t.status === "queued";
  if (active && w && (w.state === "asleep" || w.state === "offline")) return st(w.state);
  switch (t.status) {
    case "needs_you":
      return st("need");
    case "failed":
      return st("failed");
    case "ready":
    case "merged":
      return st("ready");
    case "paused":
      return st("asleep");
    case "stopped":
      return st("offline");
    default:
      return st("working");
  }
}

export function sessionStatus(s: Session): Status {
  switch (s.state) {
    case "needs_you":
      return st("need");
    case "idle":
      return st("ready");
    case "ended":
      return st("offline");
    default:
      return st("working");
  }
}

/** A short plain-words detail next to a task's status word. A paused task on a worker that is
 * connected was paused by the person; on an asleep or offline worker, by sleep. */
export function taskDetail(t: Task, w?: Worker): string {
  switch (t.status) {
    case "queued":
      return "waiting for a free worker";
    case "ready":
      return t.pull_request ? `pull request #${t.pull_request.number} open` : "ready to review";
    case "merged":
      return "merged";
    case "paused":
      return w && w.state !== "asleep" && w.state !== "offline" ? "paused by you" : "paused, will resume";
    case "stopped":
      return "stopped by you";
    default:
      return "";
  }
}

/** Where a worker's agents sign in (ADR-026), in plain words. */
export const LOGIN: Record<AgentLogin, string> = {
  broker_proxy: "From the website, through the broker (default)",
  broker_env: "From the website, in the agent's environment",
  own: "The login already on this worker",
};

/** The login a new session really gets (ADR-026): the website lends one only once a token is
 * stored and has not ended; until then every session uses the login already on the worker. */
export function loginInEffect(login: AgentLogin, v?: VaultStatus): string {
  if (login === "own") return LOGIN.own;
  const lendable = !!v?.present && (v.days_left === null || v.days_left > 0);
  return lendable ? LOGIN[login] : `${LOGIN.own} (the website has no login to lend yet)`;
}

/** Where pull requests live, in a sentence: "GitHub" only when the forge is GitHub. */
export const forgeName = (forge: ForgeKind | undefined): string => (forge === "github" ? "GitHub" : "the local forge");

/** The pull request link's words: "Open on GitHub" only when the forge is GitHub. */
export const openPullRequestLabel = (forge: ForgeKind | undefined): string =>
  forge === "github" ? "Open on GitHub" : "Open pull request";

/** One line about the broker's lendable Claude login (Settings > Connections). */
export function vaultLine(v: VaultStatus): string {
  if (!v.present) return "Not set up. Workers use the login on their own computer.";
  const d = v.days_left ?? 0;
  if (d < 0) return "Ended. Workers use the login on their own computer until you sign in again.";
  if (d === 0) return "Ends today. Sign in again.";
  return `Ends in ${d} ${d === 1 ? "day" : "days"}.${v.sign_in_again ? " Sign in again." : ""}`;
}
