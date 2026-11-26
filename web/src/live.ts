import { useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import type { AuditEvent } from "./gen/AuditEvent";
import type { Live } from "./gen/Live";
import type { Snapshot } from "./gen/Snapshot";
import type { Step } from "./gen/Step";
import type { VaultStatus } from "./gen/VaultStatus";

function upsert<T extends { id: string }>(list: T[], item: T): T[] {
  const i = list.findIndex((x) => x.id === item.id);
  if (i < 0) return [...list, item];
  const next = list.slice();
  next[i] = item;
  return next;
}

function strip<T extends { type: string }>(ev: T): Omit<T, "type"> {
  const { type: _type, ...rest } = ev;
  return rest;
}

/** Applies one server-sent event to the cached Snapshot. Step and audit events do not touch it. */
export function applyLive(s: Snapshot, ev: Live): Snapshot {
  switch (ev.type) {
    case "worker":
      return { ...s, workers: upsert(s.workers, strip(ev)) };
    case "worker_gone":
      return { ...s, workers: s.workers.filter((w) => w.id !== ev.id) };
    case "pairing":
      return { ...s, pairings: upsert(s.pairings, strip(ev)) };
    case "pairing_gone":
      return { ...s, pairings: s.pairings.filter((p) => p.id !== ev.id) };
    case "task":
      return { ...s, tasks: upsert(s.tasks, strip(ev)) };
    case "session":
      return { ...s, sessions: upsert(s.sessions, strip(ev)) };
    case "approval":
      return { ...s, approvals: upsert(s.approvals, strip(ev)) };
    case "plan":
      return { ...s, plans: upsert(s.plans, strip(ev)) };
    case "message":
      return { ...s, messages: upsert(s.messages, strip(ev)) };
    case "step":
    case "audit":
    case "vault":
      return s;
  }
}

export function appendAudit(list: AuditEvent[], ev: AuditEvent): AuditEvent[] {
  return list.some((a) => a.seq === ev.seq) ? list : [...list, ev];
}

export function appendStep(list: Step[], step: Step): Step[] {
  const next = [...list, step];
  return next.length > 500 ? next.slice(-500) : next;
}

export type LiveState = "connecting" | "connected" | "reconnecting";

/** Opens /api/live once and folds every event into the query cache. */
export function useLive(enabled: boolean): LiveState {
  const qc = useQueryClient();
  const [state, setState] = useState<LiveState>("connecting");
  useEffect(() => {
    if (!enabled) return;
    const es = new EventSource("/api/live", { withCredentials: true });
    es.onopen = () => {
      setState("connected");
      // Events sent while we were away are lost; read the whole snapshot again.
      void qc.invalidateQueries({ queryKey: ["snapshot"] });
    };
    es.onerror = () => setState("reconnecting");
    es.onmessage = (msg: MessageEvent<string>) => {
      let ev: Live;
      try {
        ev = JSON.parse(msg.data) as Live;
      } catch {
        return;
      }
      if (ev.type === "step") {
        qc.setQueryData<Step[]>(["steps", ev.session], (old) => (old ? appendStep(old, ev.step) : old));
      } else if (ev.type === "vault") {
        qc.setQueryData<VaultStatus>(["vault"], strip(ev));
      } else if (ev.type === "audit") {
        const a = strip(ev);
        qc.setQueryData<AuditEvent[]>(["audit"], (old) => (old ? appendAudit(old, a) : old));
      } else {
        qc.setQueryData<Snapshot>(["snapshot"], (old) => (old ? applyLive(old, ev) : old));
      }
    };
    return () => es.close();
  }, [enabled, qc]);
  return state;
}

/** Folds an API response (a Task, Plan, Session…) into the cached snapshot, the same way a live event would. */
export function useApply(): (ev: Live) => void {
  const qc = useQueryClient();
  return (ev) => qc.setQueryData<Snapshot>(["snapshot"], (old) => (old ? applyLive(old, ev) : old));
}
