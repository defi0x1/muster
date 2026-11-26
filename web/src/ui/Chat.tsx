import { useEffect, useRef, useState } from "react";
import { api, useMe, userName } from "../api";
import type { Approval } from "../gen/Approval";
import type { Decide } from "../gen/Decide";
import type { Message } from "../gen/Message";
import type { Plan } from "../gen/Plan";
import type { Say } from "../gen/Say";
import type { Snapshot } from "../gen/Snapshot";
import { useApply } from "../live";
import { completeMention, mentionOptions, mentionQuery, parseMention } from "../mention";
import { sessionStatus } from "../status";
import { St, useAct } from "./common";

/** The right-hand panel on Home: the communicator chat, proposed plans, Needs you rows and the ask bar. */
export function ChatPanel({ s }: { s: Snapshot }) {
  const comm = s.sessions.find((x) => x.communicator && x.state !== "ended");
  const msgs = useRef<HTMLDivElement>(null);
  const count = s.messages.length + s.plans.length;
  useEffect(() => {
    msgs.current?.scrollTo({ top: msgs.current.scrollHeight });
  }, [count]);
  return (
    <aside className="wbctx" aria-label="Communicator">
      <div className="ptabs">
        <b>Communicator</b>
        <span className="grow" />
        {comm ? <St s={sessionStatus(comm)} /> : null}
      </div>
      <div className="hmsgs" ref={msgs}>
        {s.messages.length || s.plans.length ? (
          <>
            {s.messages.map((m) => <ChatLine key={m.id} m={m} />)}
            {s.plans.map((p) => <PlanCard key={p.id} s={s} p={p} />)}
          </>
        ) : (
          <div className="muted s" style={{ padding: 12 }}>
            Say what you want done. The communicator splits it into tasks and gives each one to a worker. Type @ and a
            worker name to talk to one worker, or @ and a task id to steer its session.
          </div>
        )}
      </div>
      <div className="askdock">
        <NeedsYou s={s} />
        <AskBar s={s} />
      </div>
    </aside>
  );
}

function ChatLine({ m }: { m: Message }) {
  const me = userName(useMe().data);
  const queued = m.queued ? <div className="s" style={{ opacity: 0.75 }}>Queued. Delivered when {m.to} wakes.</div> : null;
  if (m.from === "You" || (me && m.from === me)) {
    const { target, body } = parseMention(m.text);
    return (
      <div className="m user">
        {target ? <><span className="mention">@{target}</span> {body}</> : m.text}
        {queued}
      </div>
    );
  }
  const comm = m.from.toLowerCase() === "communicator";
  return (
    <div className={`m agent${comm ? "" : " wk"}`}>
      <b>{comm ? "Communicator" : m.from}{!comm && m.to && m.to !== "You" && m.to !== me ? ` → ${m.to}` : ""}</b>
      {m.text}
      {queued}
    </div>
  );
}

function PlanCard({ s, p }: { s: Snapshot; p: Plan }) {
  const apply = useApply();
  const decide = useAct((ok: boolean) => api.post<Plan>(`/api/plans/${p.id}/${ok ? "approve" : "reject"}`), (r) =>
    apply({ type: "plan", ...r }),
  );
  if (p.state === "approved") return <div className="ev">Plan approved: {p.tasks.length} task{p.tasks.length === 1 ? "" : "s"} started. See them on the graph.</div>;
  if (p.state === "rejected") return <div className="ev">Plan rejected: {p.summary}</div>;
  return (
    <div className="m plan">
      <div className="eyebrow">Proposed plan · {p.tasks.length} task{p.tasks.length === 1 ? "" : "s"}</div>
      <p style={{ marginTop: 4 }}>{p.summary}</p>
      {p.tasks.map((t, i) => (
        <div className="ptask" key={i}>
          <b>{t.title}</b>
          <div className="kv">
            <span>Runs on</span>
            <span>
              {s.workers.find((w) => w.id === t.worker)?.name ?? t.worker} <span className="muted">· {t.reason}</span>
            </span>
            <span>Goal</span>
            <span>{t.goal}</span>
            <span>Changes only</span>
            <span className="mono">{t.owned_paths.join("  ") || "nothing"}</span>
          </div>
        </div>
      ))}
      {p.tasks.length > 1 ? <div className="note" style={{ marginTop: 8 }}>The tasks change different files, so they can run at the same time.</div> : null}
      <div className="row" style={{ marginTop: 8 }}>
        <button className="btn primary" disabled={decide.isPending} onClick={() => decide.mutate(true)}>Approve and run</button>
        <button className="btn" disabled={decide.isPending} onClick={() => decide.mutate(false)}>Reject</button>
      </div>
    </div>
  );
}

/** Open approvals, each with Approve and Deny on the row. Also shown under a task. */
export function NeedsYou({ s, task }: { s: Snapshot; task?: string }) {
  const open = s.approvals.filter((a) => a.state === "open" && (!task || a.task === task));
  if (!open.length) return null;
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
      {open.map((a) => <ApprovalRow key={a.id} s={s} a={a} />)}
    </div>
  );
}

function ApprovalRow({ s, a }: { s: Snapshot; a: Approval }) {
  const apply = useApply();
  const decide = useAct((allow: boolean) => api.post<Approval>(`/api/approvals/${a.id}`, { allow } satisfies Decide), (r) =>
    apply({ type: "approval", ...r }),
  );
  const worker = s.workers.find((w) => w.id === a.worker)?.name ?? a.worker;
  return (
    <div className="nrow" role="group" aria-label="Needs you">
      <St s={{ kind: "need", word: "Needs you" }} />
      <div className="grow">
        <b>{a.tool}</b>
        <div className="muted s">{a.summary}</div>
        <div className="muted s">{worker}{a.task ? ` · ${a.task}` : ""} · the task waits for you</div>
      </div>
      <div className="row" style={{ flexWrap: "nowrap" }}>
        <button className="btn sm good" disabled={decide.isPending} onClick={() => decide.mutate(true)}>Approve</button>
        <button className="btn sm bad" disabled={decide.isPending} onClick={() => decide.mutate(false)}>Deny</button>
      </div>
    </div>
  );
}

function AskBar({ s }: { s: Snapshot }) {
  const [draft, setDraft] = useState("");
  const [sel, setSel] = useState(0);
  const [closed, setClosed] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const apply = useApply();
  const send = useAct((text: string) => api.post<Message>("/api/say", { text } satisfies Say), (m) => {
    apply({ type: "message", ...m });
    setDraft("");
  });
  const q = closed ? null : mentionQuery(draft);
  const opts = q === null ? [] : mentionOptions(s, q);
  const cur = Math.min(sel, Math.max(0, opts.length - 1));

  const complete = (value: string) => {
    setDraft(completeMention(draft, value));
    setSel(0);
    input.current?.focus();
  };
  const submit = () => {
    const text = draft.trim();
    if (text && !send.isPending) send.mutate(text);
  };
  const onKey = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (opts.length) {
      if (e.key === "Tab") {
        e.preventDefault();
        complete(opts[cur].value);
        return;
      }
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        setSel((cur + (e.key === "ArrowDown" ? 1 : opts.length - 1)) % opts.length);
        return;
      }
      if (e.key === "Escape") {
        setClosed(true);
        return;
      }
    }
    if (e.key === "Enter") {
      e.preventDefault();
      submit();
    }
  };

  return (
    <div style={{ position: "relative" }}>
      {opts.length ? (
        <div className="mpop" role="listbox" aria-label="Mention a worker or session">
          {opts.map((o, i) => (
            <button key={o.kind + o.value} className="mopt" role="option" aria-selected={i === cur}
              onMouseDown={(e) => e.preventDefault()} onClick={() => complete(o.value)}>
              <span className="mk">{o.kind}</span>
              <b>@{o.value}</b>
              <span className="muted s ell">{o.sub}</span>
            </button>
          ))}
          <div className="mfoot"><span><kbd>tab</kbd> complete</span><span><kbd>&crarr;</kbd> send</span></div>
        </div>
      ) : null}
      <div className="askbar">
        <input ref={input} type="text" value={draft} placeholder="Ask the communicator to do something…" aria-label="Ask the communicator"
          onChange={(e) => { setDraft(e.target.value); setSel(0); setClosed(false); }} onKeyDown={onKey} />
        <button className="btn primary" aria-label="Send" title="Send" disabled={!draft.trim() || send.isPending} onClick={submit}>
          <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
            <path d="M8 13V3M3.5 7.5 8 3l4.5 4.5" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </button>
      </div>
    </div>
  );
}
