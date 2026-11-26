import type { Snapshot } from "./gen/Snapshot";
import type { Task } from "./gen/Task";
import type { Worker } from "./gen/Worker";

export const worker = (over: Partial<Worker> = {}): Worker => ({
  id: "w-1", name: "office-pc", folder: "~/projects/shop", scope: "folder", state: "ready",
  agent_login: "broker_proxy", role: null, context: null, fingerprint: "ab:cd", last_seen_ms: 0, ...over,
});

export const task = (over: Partial<Task> = {}): Task => ({
  id: "t-101", title: "Fix the export test", goal: "Make it pass", kind: "planned", status: "working",
  worker: "w-1", agent: "claude", branch: "muster/t-101", owned_paths: ["src/export"], pull_request: null,
  reason: null, plan: null, ...over,
});

export const snapshot = (over: Partial<Snapshot> = {}): Snapshot => ({
  repository: "acme/shop", workers: [], pairings: [], tasks: [], sessions: [], approvals: [], plans: [], messages: [], ...over,
});
