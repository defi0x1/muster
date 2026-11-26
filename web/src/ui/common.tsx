import { createContext, useCallback, useContext, useState, type ReactNode } from "react";
import { useMutation } from "@tanstack/react-query";
import type { Status, StKind } from "../status";

const ICON: Record<StKind, ReactNode> = {
  need: (
    <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
      <path d="M6 .8 11.2 6 6 11.2.8 6Z" fill="currentColor" />
      <rect x="5.4" y="3" width="1.2" height="3.6" fill="#fff" />
      <rect x="5.4" y="7.6" width="1.2" height="1.2" fill="#fff" />
    </svg>
  ),
  failed: (
    <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
      <rect x="1" y="1" width="10" height="10" rx="1.5" fill="currentColor" />
      <path d="M4 4l4 4M8 4l-4 4" stroke="#fff" strokeWidth="1.3" fill="none" />
    </svg>
  ),
  working: (
    <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
      <circle cx="6" cy="6" r="4.2" fill="none" stroke="currentColor" strokeWidth="1.7" strokeDasharray="14 12">
        <animateTransform attributeName="transform" type="rotate" from="0 6 6" to="360 6 6" dur="1.2s" repeatCount="indefinite" />
      </circle>
    </svg>
  ),
  ready: (
    <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
      <circle cx="6" cy="6" r="5" fill="currentColor" />
      <path d="M3.6 6.2l1.7 1.7 3.2-3.4" stroke="#fff" fill="none" strokeWidth="1.3" />
    </svg>
  ),
  asleep: (
    <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
      <path d="M8.5 7.8A4 4 0 0 1 4.2 3.5 4 4 0 1 0 8.5 7.8Z" fill="currentColor" />
    </svg>
  ),
  offline: (
    <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
      <circle cx="6" cy="6" r="4.3" fill="none" stroke="currentColor" strokeWidth="1.4" />
      <path d="M3 9l6-6" stroke="currentColor" strokeWidth="1.4" />
    </svg>
  ),
};

/** Icon plus word, always together. */
export function St({ s, detail }: { s: Status; detail?: string }) {
  return (
    <span className={`st ${s.kind}`}>
      {ICON[s.kind]}
      <span>{s.word}</span>
      {detail ? <span className="muted">· {detail}</span> : null}
    </span>
  );
}

const ToastCtx = createContext<(text: string) => void>(() => {});
export const useToast = () => useContext(ToastCtx);

export function ToastProvider({ children }: { children: ReactNode }) {
  const [text, setText] = useState("");
  const show = useCallback((t: string) => {
    setText(t);
    window.setTimeout(() => setText((cur) => (cur === t ? "" : cur)), 3000);
  }, []);
  return (
    <ToastCtx.Provider value={show}>
      {children}
      {text ? (
        <div className="toast" role="status">
          {text}
        </div>
      ) : null}
    </ToastCtx.Provider>
  );
}

/** A mutation that shows its error as a toast. The live stream brings the result back into the snapshot. */
export function useAct<A, R>(fn: (arg: A) => Promise<R>, onDone?: (r: R) => void) {
  const toast = useToast();
  return useMutation({ mutationFn: fn, onSuccess: onDone, onError: (e: Error) => toast(e.message) });
}

export function ago(ms: number): string {
  if (!ms) return "never";
  const s = Math.max(0, Math.round((Date.now() - ms) / 1000));
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86400) return `${Math.round(s / 3600)} h ago`;
  return new Date(ms).toLocaleDateString();
}

export function clock(ms: number): string {
  return new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

export function Confirm(props: { title: string; children: ReactNode; ok: string; onOk: () => void; onCancel: () => void }) {
  return (
    <div className="overlay" onClick={props.onCancel}>
      <div className="modal" role="dialog" aria-modal="true" aria-label={props.title} onClick={(e) => e.stopPropagation()}>
        <h3>{props.title}</h3>
        <div className="muted">{props.children}</div>
        <div className="row">
          <button className="btn primary" autoFocus onClick={props.onOk}>
            {props.ok}
          </button>
          <button className="btn" onClick={props.onCancel}>
            Cancel
          </button>
        </div>
      </div>
    </div>
  );
}
