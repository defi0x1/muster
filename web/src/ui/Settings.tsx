import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, useMe, userName, useSnapshot, useVault } from "../api";
import type { VaultPut } from "../gen/VaultPut";
import type { VaultStatus } from "../gen/VaultStatus";
import type { AuditEvent } from "../gen/AuditEvent";
import { LOGIN, vaultLine, workerStatus } from "../status";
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
      <ClaudeLogin />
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

const DAY_MS = 24 * 60 * 60 * 1000;

/** The login the broker lends to workers (ADR-026). The token is sent once and never shown again. */
function ClaudeLogin() {
  const v = useVault();
  const qc = useQueryClient();
  const [token, setToken] = useState("");
  const [days, setDays] = useState("");
  const save = useMutation({
    mutationFn: (body: VaultPut) => api.put<VaultStatus>("/api/vault/claude", body),
    onSuccess: (st) => {
      qc.setQueryData(["vault"], st);
      setToken("");
      setDays("");
    },
  });
  const n = Number(days);
  const badDays = days.trim() !== "" && !(Number.isInteger(n) && n > 0);
  const submit = () =>
    save.mutate({ token: token.trim(), expires_ms: days.trim() ? Date.now() + n * DAY_MS : null });
  const status = v.data;
  return (
    <div className="card">
      <h3>Claude login for workers</h3>
      <div className="srow">
        <span>
          <b>Claude</b>{" "}
          {status?.present ? (
            <span className={`pill ${status.sign_in_again ? "warn" : "good"}`}>{status.sign_in_again ? "Needs you" : "Lent"}</span>
          ) : (
            <span className="pill">Own login</span>
          )}
          <br />
          <span className="muted s">
            {v.isPending ? "Loading…" : v.isError ? `Could not read: ${v.error.message}` : status ? vaultLine(status) : ""}
          </span>
        </span>
      </div>
      <p className="muted s">
        Run <span className="mono">claude setup-token</span> in a terminal, approve in the browser, and paste the token here.
        The broker keeps it encrypted and never shows it again; agents get only a per-session pass.
      </p>
      <label className="field">
        <span className="s">Token</span>
        <input type="password" autoComplete="off" spellCheck={false} value={token} onChange={(e) => setToken(e.target.value)} placeholder="sk-ant-oat01-…" />
      </label>
      <label className="field">
        <span className="s">Days until it ends (leave empty for 365)</span>
        <input type="text" inputMode="numeric" value={days} onChange={(e) => setDays(e.target.value)} placeholder="365" />
      </label>
      {badDays ? <div className="note">Days must be a whole number above 0.</div> : null}
      {save.isError ? <div className="note">Could not save: {save.error.message}</div> : null}
      <div className="row">
        <button className="btn primary" disabled={!token.trim() || badDays || save.isPending} onClick={submit}>
          {status?.present ? "Replace token" : "Save token"}
        </button>
      </div>
    </div>
  );
}

const ROUTE_PILL: Record<string, string> = { kept: "good", "passes through": "warn", direct: "info" };

/** Audit lines, newest first. Also the task's Details tab. */
export function AuditLines({ events }: { events: AuditEvent[] }) {
  return (
    <div className="wire">
      {[...events].reverse().slice(0, 300).map((a) => (
        <div className="w" key={a.seq}>
          <span className="t">{clock(a.at_ms)}</span>
          <span className="mono ell">{a.actor} → {a.target}</span>
          <span className="k"><span className={`pill ${ROUTE_PILL[a.route] ?? ""}`}>{a.route}</span></span>
          <span>{a.action}{a.rule ? <span className="muted"> · rule {a.rule}</span> : null}{a.detail ? <span className="muted"> · {a.detail}</span> : null}</span>
        </div>
      ))}
    </div>
  );
}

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
        <AuditLines events={q.data} />
      ) : (
        <div className="muted s">Nothing yet.</div>
      )}
    </div>
  );
}

const THEME_KEY = "muster-theme";

/** Light or dark, kept in this browser. */
export function setTheme(light: boolean) {
  document.documentElement.classList.toggle("light", light);
  try {
    localStorage.setItem(THEME_KEY, light ? "light" : "dark");
  } catch {
    /* storage blocked: this page only */
  }
}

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
    setTheme(on);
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
