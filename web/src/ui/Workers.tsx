import { useState } from "react";
import { Link } from "@tanstack/react-router";
import { api, useSnapshot, useVault } from "../api";
import type { AgentLogin } from "../gen/AgentLogin";
import type { Snapshot } from "../gen/Snapshot";
import type { Worker } from "../gen/Worker";
import type { WorkerSettings } from "../gen/WorkerSettings";
import { useApply } from "../live";
import { LOGIN, loginInEffect, taskStatus, workerStatus } from "../status";
import { ago, St, useAct } from "./common";

const activeTasks = (s: Snapshot, w: Worker) =>
  s.tasks.filter((t) => t.worker === w.id && ["queued", "working", "needs_you", "ready", "paused"].includes(t.status));

/** S-08 Workers. */
export function Workers() {
  const s = useSnapshot().data!;
  const asleep = s.workers.filter((w) => w.state === "asleep").length;
  return (
    <div className="pad">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h2>Workers</h2>
        <Link className="btn primary" to="/workers/add">Add a worker</Link>
      </div>
      <div className="muted">
        {s.workers.length} worker{s.workers.length === 1 ? "" : "s"}
        {asleep ? ` · ${asleep} asleep` : ""}. Asleep is fine: tasks wait and continue when the worker wakes.
      </div>
      {s.pairings.length ? (
        <div className="notice row" style={{ justifyContent: "space-between" }}>
          <span>{s.pairings.length} worker{s.pairings.length === 1 ? " is" : "s are"} waiting for you to confirm the code.</span>
          <Link className="btn sm primary" to="/workers/add">Confirm</Link>
        </div>
      ) : null}
      {s.workers.length ? (
        <div className="grid">{s.workers.map((w) => <WorkerCard key={w.id} s={s} w={w} />)}</div>
      ) : (
        <div className="empty">
          <p><b>No workers yet.</b></p>
          <p>Connect your first computer. It connects out to this website, so nothing is opened on your network.</p>
        </div>
      )}
    </div>
  );
}

function WorkerCard({ s, w }: { s: Snapshot; w: Worker }) {
  const mine = activeTasks(s, w);
  const away = w.state === "asleep" || w.state === "offline";
  return (
    <div className="card">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h3>{w.name}</h3>
        <St s={workerStatus(w)} />
      </div>
      <div className="mono muted ell">{w.folder}</div>
      <div className="row">
        <span className="pill">{w.scope === "folder" ? "One folder" : "Whole computer"}</span>
        {w.role ? <span className="pill info">{w.role}</span> : null}
      </div>
      <div className="row">
        {mine.length ? (
          mine.map((t) => (
            <Link key={t.id} className="pill" to="/tasks/$taskId" params={{ taskId: t.id }} style={{ gap: 6, textDecoration: "none" }}>
              <St s={taskStatus(t, w)} /> <span className="mono">{t.id}</span>
            </Link>
          ))
        ) : (
          <span className="muted">No tasks</span>
        )}
      </div>
      <div className="muted s">
        {away ? `Last seen ${ago(w.last_seen_ms)}${mine.length ? ` · ${mine.length} task${mine.length === 1 ? "" : "s"} paused, will resume` : ""}` : "Connected"}
      </div>
      <div className="row">
        <Link className="btn sm" to="/workers/$workerId" params={{ workerId: w.id }}>Open</Link>
      </div>
    </div>
  );
}

/** S-09 Worker: overview and settings. */
export function WorkerPage({ id }: { id: string }) {
  const s = useSnapshot().data!;
  const [tab, setTab] = useState<"overview" | "settings">("overview");
  const vault = useVault().data;
  const w = s.workers.find((x) => x.id === id);
  if (!w) return <div className="pad muted">No worker {id}. <Link to="/workers">All workers</Link></div>;
  const tasks = s.tasks.filter((t) => t.worker === w.id);
  const sessions = s.sessions.filter((x) => x.worker === w.id && x.state !== "ended");
  return (
    <div className="pad">
      <div className="row"><Link className="btn sm" to="/workers">All workers</Link></div>
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h2>{w.name}</h2>
        <St s={workerStatus(w)} />
      </div>
      <div className="stabs">
        <button className="chip" aria-pressed={tab === "overview"} onClick={() => setTab("overview")}>Overview</button>
        <button className="chip" aria-pressed={tab === "settings"} onClick={() => setTab("settings")}>Settings</button>
      </div>
      {tab === "overview" ? (
        <>
          <div className="grid">
            <div className="card">
              <h3>Status</h3>
              <div className="kv">
                <span>State</span><span><St s={workerStatus(w)} /></span>
                <span>Folder</span><span className="mono">{w.folder}</span>
                <span>Runs as</span><span>{w.scope === "folder" ? "one folder (terminal tab)" : "the whole computer"}</span>
                <span>Agent login</span><span>{loginInEffect(w.agent_login, vault)}</span>
                <span>Last seen</span><span>{ago(w.last_seen_ms)}</span>
                <span>Key</span><span className="mono ell">{w.fingerprint}</span>
                <span>Sessions</span><span>{sessions.length} running</span>
              </div>
            </div>
            <div className="card">
              <h3>Context</h3>
              {w.role || w.context ? (
                <div className="kv">
                  <span>Role</span><span>{w.role ?? "none"}</span>
                  <span>What it is for</span><span>{w.context ?? "none"}</span>
                </div>
              ) : (
                <div className="muted s">No context. Sessions on this worker start with only their task.</div>
              )}
              <div className="row"><button className="btn sm" onClick={() => setTab("settings")}>{w.role || w.context ? "Edit context" : "Add context"}</button></div>
            </div>
          </div>
          <div className="card">
            <h3>Tasks on this worker</h3>
            {tasks.length ? (
              tasks.map((t) => (
                <Link key={t.id} className="srow lnk" to="/tasks/$taskId" params={{ taskId: t.id }}>
                  <span className="ell">{t.id} · {t.title}</span>
                  <St s={taskStatus(t, w)} />
                </Link>
              ))
            ) : (
              <div className="muted">No tasks right now.</div>
            )}
          </div>
        </>
      ) : (
        <SettingsForm key={w.id} w={w} />
      )}
    </div>
  );
}

function SettingsForm({ w }: { w: Worker }) {
  const [role, setRole] = useState(w.role ?? "");
  const [context, setContext] = useState(w.context ?? "");
  const [login, setLogin] = useState<AgentLogin>(w.agent_login);
  const apply = useApply();
  const save = useAct(
    (body: WorkerSettings) => api.put<Worker>(`/api/workers/${w.id}/settings`, body),
    (r) => apply({ type: "worker", ...r }),
  );
  const dirty = role !== (w.role ?? "") || context !== (w.context ?? "") || login !== w.agent_login;
  return (
    <div className="card">
      <h3>Context for this worker</h3>
      <p className="muted s">
        Optional. Say what this worker is for. Every new session starts with this, then adds its own. Running sessions keep
        what they started with. Leave everything empty for a general worker.
      </p>
      <label className="field">
        <span className="s muted">Role</span>
        <input type="text" value={role} placeholder="for example reviewer" onChange={(e) => setRole(e.target.value)} />
      </label>
      <label className="field">
        <span className="s muted">What it is for</span>
        <textarea rows={3} value={context} placeholder="What this worker does, what it must not do" onChange={(e) => setContext(e.target.value)} />
      </label>
      <b>Where do its agents sign in?</b>
      <div className="row">
        {(Object.keys(LOGIN) as AgentLogin[]).map((k) => (
          <button key={k} className="chip" aria-pressed={login === k} onClick={() => setLogin(k)}>{LOGIN[k]}</button>
        ))}
      </div>
      <div className="row">
        <button className="btn sm primary" disabled={!dirty || save.isPending}
          onClick={() => save.mutate({ role: role.trim() || null, context: context.trim() || null, agent_login: login })}>
          {save.isSuccess && !dirty ? "Saved" : "Save"}
        </button>
      </div>
    </div>
  );
}
