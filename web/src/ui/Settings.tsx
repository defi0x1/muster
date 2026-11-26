import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, useMe, userName, useSnapshot } from "../api";
import type { AuditEvent } from "../gen/AuditEvent";
import { LOGIN, workerStatus } from "../status";
import { clock, St } from "./common";

type Tab = "connections" | "audit" | "account";

/** S-10 Settings: connections, audit log, account. */
export function Settings() {
  const [tab, setTab] = useState<Tab>("connections");
  const tabs: [Tab, string][] = [["connections", "Connections"], ["audit", "Audit log"], ["account", "Account"]];
  return (
    <div className="pad">
      <h2>Settings</h2>
      <div className="stabs">
        {tabs.map(([k, label]) => (
          <button key={k} className="chip" aria-pressed={tab === k} onClick={() => setTab(k)}>{label}</button>
        ))}
      </div>
      {tab === "connections" ? <Connections /> : tab === "audit" ? <Audit /> : <Account />}
    </div>
  );
}

function Connections() {
  const s = useSnapshot().data!;
  const me = useMe().data;
  return (
    <>
      <div className="card">
        <h3>Accounts</h3>
        <div className="srow">
          <span>
            <b>GitHub</b> <span className="pill good">Connected</span>
            <br />
            <span className="muted s">
              Signed in as @{userName(me) || "you"} · {s.repository ? `${s.repository} only` : "no repository chosen yet"} · no SSH key
            </span>
          </span>
        </div>
      </div>
      <div className="card">
        <h3>Workers</h3>
        {s.workers.length ? (
          s.workers.map((w) => (
            <div key={w.id} className="srow">
              <span>
                <b>{w.name}</b> <span className="mono muted s">{w.folder}</span>
                <br />
                <span className="muted s">Agent login: {LOGIN[w.agent_login].toLowerCase()}</span>
              </span>
              <St s={workerStatus(w)} />
            </div>
          ))
        ) : (
          <div className="muted s">No workers yet.</div>
        )}
      </div>
    </>
  );
}

const ROUTE_PILL: Record<string, string> = { kept: "good", "passes through": "warn", direct: "info" };

function Audit() {
  const q = useQuery({ queryKey: ["audit"], queryFn: () => api.get<AuditEvent[]>("/api/audit") });
  return (
    <div className="card">
      <h3>Audit log</h3>
      <p className="muted s">
        Every task, agent message, account lease and terminal session. Append-only. Content that passes through is not
        stored, only the fact that it happened.
      </p>
      {q.isPending ? (
        <div className="muted s">Loading…</div>
      ) : q.isError ? (
        <div className="note">Could not read the audit log: {q.error.message}</div>
      ) : q.data.length ? (
        <div className="wire">
          {[...q.data].reverse().slice(0, 300).map((a) => (
            <div className="w" key={a.seq}>
              <span className="t">{clock(a.at_ms)}</span>
              <span className="mono ell">{a.actor} → {a.target}</span>
              <span className="k"><span className={`pill ${ROUTE_PILL[a.route] ?? ""}`}>{a.route}</span></span>
              <span>{a.action}{a.rule ? <span className="muted"> · rule {a.rule}</span> : null}</span>
            </div>
          ))}
        </div>
      ) : (
        <div className="muted s">Nothing yet.</div>
      )}
    </div>
  );
}

const THEME_KEY = "muster-theme";

export function loadTheme() {
  try {
    document.documentElement.classList.toggle("light", localStorage.getItem(THEME_KEY) === "light");
  } catch {
    /* storage blocked: stay dark */
  }
}

function Account() {
  const me = useMe().data;
  const [light, setLight] = useState(document.documentElement.classList.contains("light"));
  const set = (on: boolean) => {
    setLight(on);
    document.documentElement.classList.toggle("light", on);
    try {
      localStorage.setItem(THEME_KEY, on ? "light" : "dark");
    } catch {
      /* ignore */
    }
  };
  return (
    <div className="card">
      <h3>Account</h3>
      <div className="kv">
        <span>Signed in</span><span>@{userName(me) || "you"} with GitHub</span>
        <span>Communicator</span><span>runs next to the broker on this computer</span>
      </div>
      <b>Theme</b>
      <div className="row">
        <button className="chip" aria-pressed={!light} onClick={() => set(false)}>Dark</button>
        <button className="chip" aria-pressed={light} onClick={() => set(true)}>Light</button>
      </div>
    </div>
  );
}
