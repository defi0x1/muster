import { useState } from "react";
import { Link, useNavigate } from "@tanstack/react-router";
import { useQuery } from "@tanstack/react-query";
import { api, useMe } from "../api";
import type { Message } from "../gen/Message";
import type { Say } from "../gen/Say";
import type { Snapshot } from "../gen/Snapshot";
import type { Step } from "../gen/Step";
import type { Task } from "../gen/Task";
import { useApply } from "../live";
import { openPullRequestLabel, taskDetail, taskStatus } from "../status";
import { NeedsYou } from "./Chat";
import { clock, St, useAct } from "./common";
import { Screen } from "./Screen";

type Tab = "conversation" | "screen" | "changes";

/** S-06 Task, shown in the side panel of Home. */
export function TaskPanel({ s, t }: { s: Snapshot; t: Task }) {
  const [tab, setTab] = useState<Tab>("conversation");
  const w = s.workers.find((x) => x.id === t.worker);
  const session = s.sessions
    .filter((x) => x.task === t.id && !x.communicator)
    .sort((a, b) => b.started_ms - a.started_ms)[0];
  const away = !!w && (w.state === "asleep" || w.state === "offline");
  const running = t.status === "working" || t.status === "needs_you" || t.status === "queued" || t.status === "paused";
  const apply = useApply();
  const stop = useAct(() => api.post<Task>(`/api/tasks/${t.id}/stop`), (r) => apply({ type: "task", ...r }));
  const navigate = useNavigate();
  // A new attempt is a new task (same goal, new branch); open it.
  const retry = useAct(
    () => api.post<Task>(`/api/tasks/${t.id}/retry`),
    (r) => {
      apply({ type: "task", ...r });
      void navigate({ to: "/tasks/$taskId", params: { taskId: r.id } });
    },
  );

  return (
    <aside className="wbctx" aria-label="Task">
      <div className="pad">
        <div className="row">
          <Link className="btn sm ghost" to="/">&larr; Communicator</Link>
        </div>
        <div className="row" style={{ justifyContent: "space-between", flexWrap: "nowrap" }}>
          <h2 className="ell">{t.title}</h2>
          <St s={taskStatus(t, w)} detail={taskDetail(t, w)} />
        </div>
        {t.status === "stopped" ? (
          <div className="banner">
            <div><b>You stopped this task</b><p>The branch {t.branch} keeps what was done so far. Nothing was merged.</p></div>
            <div className="row"><button className="btn sm primary" disabled={retry.isPending} onClick={() => retry.mutate(undefined)}>Start it again</button></div>
          </div>
        ) : t.status === "failed" ? (
          <div className="banner bad">
            <div><b>This task failed</b><p>The agent could not finish. Its steps below show where it stopped. Nothing was merged.</p></div>
            <div className="row"><button className="btn sm primary" disabled={retry.isPending} onClick={() => retry.mutate(undefined)}>Retry</button></div>
          </div>
        ) : null}
        {away ? (
          <div className="notice">
            <b>{w.name}</b> is {w.state}. You can see this task's state, not its screen. It continues when the worker wakes.
          </div>
        ) : null}
        <div className="card soft">
          <div className="eyebrow">Goal (fixed)</div>
          <p>{t.goal}</p>
          <p className="muted s">
            {t.id} · on {w?.name ?? "no worker yet"} · {t.owned_paths.length ? `changes only ${t.owned_paths.join(", ")}` : "changes no files"}
            {t.kind === "own_session" ? " · started from the worker's tab" : ""}. A new request becomes a new task.
          </p>
          {t.reason ? <p className="muted s">Why this worker: {t.reason}</p> : null}
        </div>
        <NeedsYou s={s} task={t.id} />
        {t.status === "paused" && !away ? (
          <div className="banner">
            <div><b>You paused this task</b><p>The agent is stopped where it was. Nothing is lost.</p></div>
          </div>
        ) : null}
        {running ? <Controls t={t} away={away} stopping={stop.isPending} onStop={() => stop.mutate(undefined)} /> : null}
        <div className="stabs" role="tablist">
          {(["conversation", "screen", "changes"] as const).map((k) => (
            <button key={k} className="chip" role="tab" aria-pressed={tab === k} aria-selected={tab === k} onClick={() => setTab(k)}>
              {k[0].toUpperCase() + k.slice(1)}
            </button>
          ))}
        </div>
        {tab === "conversation" ? (
          session ? <Steps sessionId={session.id} /> : <div className="note">No session yet. It starts when a worker picks up this task.</div>
        ) : tab === "screen" ? (
          away || !w ? (
            <div className="notice">{w ? `${w.name} is ${w.state}.` : "No worker yet."} You can see this session's state, not its screen. It is shown again when the worker wakes.</div>
          ) : session && session.state !== "ended" ? (
            <Screen session={session} worker={w} branch={t.branch} />
          ) : (
            <div className="note">No live session for this task.</div>
          )
        ) : (
          <Changes t={t} worker={w?.name} />
        )}
      </div>
    </aside>
  );
}

/** Stop, and a note to the agent (sent as @task in the chat, F-4). */
function Controls({ t, away, stopping, onStop }: { t: Task; away: boolean; stopping: boolean; onStop: () => void }) {
  const id = t.id;
  const [note, setNote] = useState("");
  const apply = useApply();
  const paused = t.status === "paused";
  // Pause stops the agent's processes on the worker (SIGSTOP); Resume continues them.
  const pause = useAct(() => api.post<Task>(`/api/tasks/${id}/${paused ? "resume" : "pause"}`), (r) => apply({ type: "task", ...r }));
  const canPause = !away && (paused || t.status === "working" || t.status === "needs_you");
  const send = useAct((text: string) => api.post<Message>("/api/say", { text: `@${id} ${text}` } satisfies Say), (m) => {
    apply({ type: "message", ...m });
    setNote("");
  });
  const submit = () => note.trim() && !send.isPending && send.mutate(note.trim());
  return (
    <div className="row">
      {canPause ? (
        <button className="btn sm" disabled={pause.isPending} onClick={() => pause.mutate(undefined)}>{paused ? "Resume" : "Pause"}</button>
      ) : null}
      <button className="btn sm bad" disabled={stopping} onClick={onStop}>Stop</button>
      <input type="text" value={note} placeholder="Tell the agent something" aria-label="Note for the agent" style={{ flex: 1, minWidth: 160 }}
        onChange={(e) => setNote(e.target.value)} onKeyDown={(e) => e.key === "Enter" && submit()} />
      <button className="btn sm primary" disabled={!note.trim() || send.isPending} onClick={submit}>Send</button>
    </div>
  );
}

function Steps({ sessionId }: { sessionId: string }) {
  const q = useQuery({ queryKey: ["steps", sessionId], queryFn: () => api.get<Step[]>(`/api/sessions/${sessionId}/steps`) });
  if (q.isPending) return <div className="muted">Loading…</div>;
  if (q.isError) return <div className="note">Could not read the steps: {q.error.message}</div>;
  return (
    <div className="card">
      <h3>What the agent did</h3>
      <div className="tl">
        {q.data.length ? (
          q.data.map((st, i) => (
            <div key={i} className={`e k-${st.kind}`}>
              <span className="t">{clock(st.at_ms)}</span>
              <span>
                {st.kind === "permission" ? <St s={{ kind: "need", word: "Needs you" }} /> : null}{" "}
                {st.tool ? <span className="tool">{st.tool}</span> : null} {st.text}
              </span>
            </div>
          ))
        ) : (
          <div className="muted">Nothing yet.</div>
        )}
      </div>
    </div>
  );
}

function Changes({ t, worker }: { t: Task; worker?: string }) {
  const apply = useApply();
  const merge = useAct(() => api.post<Task>(`/api/tasks/${t.id}/merge`), (r) => apply({ type: "task", ...r }));
  const pr = t.pull_request;
  const forge = useMe().data?.forge;
  return (
    <>
      {pr ? (
        <div className="card">
          <div className="row" style={{ justifyContent: "space-between" }}>
            <b>Pull request #{pr.number} · {t.title}</b>
            <St s={{ kind: "ready", word: "Ready" }} detail={pr.merged ? "merged" : "to review"} />
          </div>
          <div className="muted">Branch <span className="mono">{t.branch}</span>{worker ? ` · opened by the agent on ${worker}` : ""}</div>
          <div className="row">
            {pr.merged ? null : (
              <button className="btn good" disabled={merge.isPending} onClick={() => merge.mutate(undefined)}>Merge pull request #{pr.number}</button>
            )}
            <a className="btn" href={pr.url} target="_blank" rel="noreferrer">{openPullRequestLabel(forge)}</a>
          </div>
        </div>
      ) : (
        <div className="card">
          <div className="kv"><span>Branch</span><span className="mono">{t.branch}</span></div>
          <div className="note">No changes yet. They appear when the agent pushes a branch.</div>
        </div>
      )}
      <p className="muted s">Agents never push to main. Each task works on its own branch, and the result comes back as a pull request.</p>
    </>
  );
}
