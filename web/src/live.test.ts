import { describe, expect, it } from "vitest";
import { appendAudit, appendStep, applyLive } from "./live";
import { snapshot, task, worker } from "./fixtures";

describe("applyLive", () => {
  it("adds a new worker without the type field", () => {
    const s = applyLive(snapshot(), { type: "worker", ...worker() });
    expect(s.workers).toEqual([worker()]);
  });

  it("replaces a worker with the same id and keeps its place", () => {
    const s0 = snapshot({ workers: [worker(), worker({ id: "w-2", name: "mac" })] });
    const s = applyLive(s0, { type: "worker", ...worker({ state: "asleep" }) });
    expect(s.workers.map((w) => [w.id, w.state])).toEqual([["w-1", "asleep"], ["w-2", "ready"]]);
    expect(s0.workers[0].state).toBe("ready");
  });

  it("removes a worker and a pairing when they are gone", () => {
    const s0 = snapshot({
      workers: [worker()],
      pairings: [{ id: "p-1", name: "mac", folder: "~/x", code: "123-456", fingerprint: "f" }],
    });
    let s = applyLive(s0, { type: "worker_gone", id: "w-1" });
    s = applyLive(s, { type: "pairing_gone", id: "p-1" });
    expect(s.workers).toEqual([]);
    expect(s.pairings).toEqual([]);
  });

  it("updates a task status", () => {
    const s = applyLive(snapshot({ tasks: [task()] }), { type: "task", ...task({ status: "ready" }) });
    expect(s.tasks[0].status).toBe("ready");
  });

  it("appends a message once even if it arrives twice", () => {
    const m = { id: "m-1", from: "You", to: "communicator", text: "hi", queued: false, at_ms: 1 };
    let s = applyLive(snapshot(), { type: "message", ...m });
    s = applyLive(s, { type: "message", ...m });
    expect(s.messages).toEqual([m]);
  });

  it("leaves the snapshot alone for step and audit events", () => {
    const s0 = snapshot();
    const step = { kind: "tool" as const, text: "Ran npm test", tool: "Bash", at_ms: 1 };
    expect(applyLive(s0, { type: "step", session: "s-1", step })).toBe(s0);
  });
});

describe("appendAudit and appendStep", () => {
  it("skips an audit line it already has", () => {
    const a = { seq: 1, at_ms: 0, actor: "you", action: "approve", target: "t-101", route: "kept", rule: null };
    expect(appendAudit(appendAudit([], a), a)).toHaveLength(1);
  });

  it("keeps the last 500 steps", () => {
    const step = { kind: "notice" as const, text: "x", tool: null, at_ms: 0 };
    const many = Array.from({ length: 500 }, () => step);
    expect(appendStep(many, { ...step, text: "last" })).toHaveLength(500);
  });
});
