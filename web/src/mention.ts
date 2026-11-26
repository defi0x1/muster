import type { Snapshot } from "./gen/Snapshot";
import { sessionStatus, workerStatus } from "./status";

export type MentionOption = { value: string; kind: "worker" | "session"; sub: string };

/** The partial name after a trailing @ in the draft, or null when no mention is being typed. */
export function mentionQuery(draft: string): string | null {
  const m = /(^|\s)@([\w-]*)$/.exec(draft);
  return m ? m[2] : null;
}

/** Workers and sessions whose name starts with the query, at most six. */
export function mentionOptions(s: Snapshot, q: string): MentionOption[] {
  const lower = q.toLowerCase();
  const out: MentionOption[] = s.workers.map((w) => ({
    value: w.name,
    kind: "worker",
    sub: `${w.folder} · ${workerStatus(w).word.toLowerCase()}`,
  }));
  for (const sess of s.sessions) {
    if (sess.communicator || sess.state === "ended") continue;
    const task = s.tasks.find((t) => t.id === sess.task);
    const worker = s.workers.find((w) => w.id === sess.worker);
    out.push({
      value: task ? task.id : sess.id,
      kind: "session",
      sub: [task?.title, worker?.name, sessionStatus(sess).word.toLowerCase()].filter(Boolean).join(" · "),
    });
  }
  return out.filter((o) => o.value.toLowerCase().startsWith(lower)).slice(0, 6);
}

/** Replaces the trailing @partial with the chosen name and a space. */
export function completeMention(draft: string, value: string): string {
  return draft.replace(/@([\w-]*)$/, `@${value} `);
}

/** Splits "@name text" into its target and the text. Anything else has no target. */
export function parseMention(text: string): { target: string | null; body: string } {
  const m = /^@([\w-]+)\s+([\s\S]*)$/.exec(text.trim());
  return m ? { target: m[1], body: m[2] } : { target: null, body: text };
}
