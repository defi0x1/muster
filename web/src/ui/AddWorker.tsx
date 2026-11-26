import { useState } from "react";
import { Link } from "@tanstack/react-router";
import { api, useSnapshot } from "../api";
import type { Pairing } from "../gen/Pairing";
import { useApply } from "../live";
import { LOGIN } from "../status";
import { useAct, useToast } from "./common";

/** S-02 Add a worker: the command, where it runs, confirm the code, paired. */
export function AddWorker() {
  const s = useSnapshot().data!;
  const [confirmed, setConfirmed] = useState<Pairing | null>(null);
  const paired = confirmed ? s.workers.find((w) => w.fingerprint === confirmed.fingerprint) : undefined;
  const step = confirmed ? 3 : s.pairings.length ? 2 : 1;

  return (
    <div className="pad">
      <div className="row"><Link className="btn sm" to="/workers">All workers</Link></div>
      <h2>Add a worker</h2>
      <div className="wsteps">
        {["1 Run the command", "2 Confirm the code", "3 Done"].map((x, i) => (
          <span key={x} className={i + 1 < step ? "done" : i + 1 === step ? "on" : ""}>{x}</span>
        ))}
      </div>

      {confirmed ? (
        <div className="card">
          {paired ? (
            <>
              <h3>{paired.name} is paired and trusted</h3>
              <div className="kv">
                <span>Folder</span><span className="mono">{paired.folder}</span>
                <span>Runs as</span><span>one folder (this terminal tab)</span>
                <span>Agent login</span><span>{LOGIN[paired.agent_login]}</span>
              </div>
              <p className="muted s">It keeps running while its terminal tab is open. Run the same command again to bring it back after a restart.</p>
            </>
          ) : (
            <>
              <h3>Confirmed</h3>
              <p className="muted">Waiting for {confirmed.name} to finish connecting…</p>
            </>
          )}
          <div className="row">
            <Link className="btn primary" to="/">Go to Home</Link>
            <button className="btn" onClick={() => setConfirmed(null)}>Add another worker</button>
          </div>
        </div>
      ) : (
        <>
          <div className="card soft">
            <b>Where should this worker run?</b>
            <div className="row">
              <button className="chip" aria-pressed="true">One folder (this terminal tab)</button>
              <button className="chip" aria-pressed="false" disabled title="Not in this build">The whole computer (background service)</button>
            </div>
            <p className="muted s">
              The worker runs in the terminal tab you paste into, for one folder, until you close the tab. Open one tab per
              worker. The whole computer is not in this build yet: only one folder works.
            </p>
          </div>
          <RunCommand />
          {s.pairings.map((p) => <PairingCard key={p.id} p={p} onConfirmed={() => setConfirmed(p)} />)}
        </>
      )}
    </div>
  );
}

/** The worker command for a folder, with Copy. Shared by Add a worker and the empty Home. */
export function RunCommand({ title = "Waiting for your computer", hint = "The tab prints a code. Nothing is trusted until you confirm it here." }: { title?: string; hint?: string }) {
  const [folder, setFolder] = useState("~/muster-workers/one");
  const toast = useToast();
  const f = folder.trim() || "<folder>";
  const cmd = `mkdir -p ${f} && cd ${f} && muster worker`;
  return (
    <div className="card">
      <h3>{title}</h3>
      <label className="field">
        <span className="s muted">Folder</span>
        <input type="text" value={folder} onChange={(e) => setFolder(e.target.value)} aria-label="Folder" />
      </label>
      <p className="muted">Paste this into Terminal on the computer you want to add.</p>
      <div className="code">{cmd}</div>
      <div className="row">
        <button className="btn sm" onClick={() => navigator.clipboard.writeText(cmd).then(() => toast("Copied"), () => toast("Could not copy"))}>Copy</button>
        <span className="muted s">{hint}</span>
      </div>
    </div>
  );
}

export function PairingCard({ p, onConfirmed }: { p: Pairing; onConfirmed: () => void }) {
  const apply = useApply();
  const confirm = useAct(() => api.post(`/api/pairings/${p.id}/confirm`), onConfirmed);
  const reject = useAct(() => api.post(`/api/pairings/${p.id}/reject`), () => apply({ type: "pairing_gone", id: p.id }));
  const busy = confirm.isPending || reject.isPending;
  return (
    <div className="card">
      <h3>Your computer found us</h3>
      <p>
        <b>{p.name}</b> in <span className="mono">{p.folder}</span> wants to join. Confirm the code in your terminal says{" "}
        <b className="mono" style={{ fontSize: 16 }}>{p.code}</b>.
      </p>
      <div className="muted s">Key <span className="mono">{p.fingerprint}</span></div>
      <div className="row">
        <button className="btn primary" disabled={busy} onClick={() => confirm.mutate(undefined)}>Yes, same code</button>
        <button className="btn bad" disabled={busy} onClick={() => reject.mutate(undefined)}>No, cancel</button>
      </div>
      <p className="muted s">If the codes differ, someone else may be pairing. Choose No and nothing is added.</p>
    </div>
  );
}
