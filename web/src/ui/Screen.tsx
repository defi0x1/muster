import { useEffect, useRef, useState } from "react";
import { Terminal } from "@xterm/xterm";
import { api } from "../api";
import type { Control } from "../gen/Control";
import type { Session } from "../gen/Session";
import type { Worker } from "../gen/Worker";
import { useApply } from "../live";
import { Confirm, useAct } from "./common";

/** A live, read-only copy of the session's terminal (F-9). Typing needs Take control and a confirmation. */
export function Screen({ session, worker, branch }: { session: Session; worker: Worker; branch: string }) {
  const box = useRef<HTMLDivElement>(null);
  const controlled = useRef(session.controlled);
  const term = useRef<Terminal | null>(null);
  const [open, setOpen] = useState(true);
  const [attempt, setAttempt] = useState(0);
  const [asking, setAsking] = useState(false);
  const apply = useApply();
  const control = useAct((take: boolean) => api.post<Session>(`/api/sessions/${session.id}/control`, { take } satisfies Control), (r) =>
    apply({ type: "session", ...r }),
  );

  controlled.current = session.controlled;
  useEffect(() => {
    if (term.current) term.current.options.disableStdin = !session.controlled;
    if (session.controlled) term.current?.focus();
  }, [session.controlled]);

  useEffect(() => {
    const css = getComputedStyle(document.documentElement);
    const t = new Terminal({
      cols: 120,
      rows: 32,
      fontSize: 12,
      fontFamily: css.getPropertyValue("--f-mono"),
      disableStdin: !controlled.current,
      theme: { background: css.getPropertyValue("--term-bg").trim(), foreground: css.getPropertyValue("--term-fg").trim() },
    });
    term.current = t;
    t.open(box.current!);
    const proto = location.protocol === "https:" ? "wss" : "ws";
    const sock = new WebSocket(`${proto}://${location.host}/api/sessions/${session.id}/screen`);
    sock.binaryType = "arraybuffer";
    setOpen(true);
    sock.onmessage = (e: MessageEvent<ArrayBuffer | string>) => t.write(typeof e.data === "string" ? e.data : new Uint8Array(e.data));
    sock.onclose = () => setOpen(false);
    const enc = new TextEncoder();
    const sub = t.onData((d) => {
      if (controlled.current && sock.readyState === WebSocket.OPEN) sock.send(enc.encode(d));
    });
    return () => {
      sub.dispose();
      sock.close();
      t.dispose();
      term.current = null;
    };
  }, [session.id, attempt]);

  return (
    <div className="card">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h3 className="ell">Screen: {worker.name} · {branch}</h3>
        {session.controlled ? <span className="pill info">You are in control</span> : <span className="pill">Viewing</span>}
      </div>
      <div className="termbox"><div ref={box} /></div>
      {open ? null : (
        <div className="row">
          <span className="muted s">The screen connection closed.</span>
          <button className="btn sm" onClick={() => setAttempt((n) => n + 1)}>Reconnect</button>
        </div>
      )}
      <div className="row">
        {session.controlled ? (
          <button className="btn sm" disabled={control.isPending} onClick={() => control.mutate(false)}>Give back</button>
        ) : (
          <button className="btn sm primary" disabled={control.isPending} onClick={() => setAsking(true)}>Take control</button>
        )}
        <span className="muted s">The same screen as the terminal tab on the worker. Typing from here needs Take control and is recorded.</span>
      </div>
      {asking ? (
        <Confirm title="Take control of this session?" ok="Take control" onCancel={() => setAsking(false)}
          onOk={() => { setAsking(false); control.mutate(true); }}>
          What you type goes straight to the agent on {worker.name}, as if you typed in its terminal tab. It is recorded in the audit log. Give it back when you are done.
        </Confirm>
      ) : null}
    </div>
  );
}
