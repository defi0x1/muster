import { useEffect } from "react";
import { Link, Outlet, useNavigate } from "@tanstack/react-router";
import { useMe, useSnapshot } from "../api";
import { useLive, type LiveState } from "../live";
import type { Snapshot } from "../gen/Snapshot";
import { Landing } from "./Landing";
import { Palette } from "./Palette";

export function Root() {
  const me = useMe();
  const signedIn = !!me.data?.signed_in;
  const live = useLive(signedIn);
  if (me.isPending) return null;
  if (me.isError) return <div className="pad muted">Cannot reach the broker on 127.0.0.1:7777. Is `muster broker` running?</div>;
  if (!signedIn) return <Landing />;
  return <App live={live} />;
}

/** Open approvals, failed tasks and tasks that need you without an approval row. */
export function needCount(s: Snapshot | undefined): number {
  if (!s) return 0;
  const open = s.approvals.filter((a) => a.state === "open");
  const tasks = s.tasks.filter(
    (t) => t.status === "failed" || (t.status === "needs_you" && !open.some((a) => a.task === t.id)),
  );
  return open.length + tasks.length;
}

const NAV = [
  { to: "/", label: "Home", key: "h", icon: <><path d="M3 11l9-8 9 8" /><path d="M5 10v10h14V10" /></> },
  { to: "/workers", label: "Workers", key: "m", icon: <><rect x="3" y="4" width="18" height="7" rx="2" /><rect x="3" y="13" width="18" height="7" rx="2" /><path d="M7 7.5h.01M7 16.5h.01" /></> },
  { to: "/settings", label: "Settings", key: "s", icon: <><circle cx="12" cy="12" r="3" /><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M4.9 19.1L7 17M17 7l2.1-2.1" /></> },
] as const;

function App({ live }: { live: LiveState }) {
  const snap = useSnapshot();
  const s = snap.data;
  const need = needCount(s);
  useGoKeys();
  const online = s ? s.workers.filter((w) => w.state === "ready" || w.state === "working").length : 0;
  const working = s ? s.tasks.filter((t) => t.status === "working").length : 0;
  return (
    <div className="app">
      <div className="shell">
        <nav className="side" aria-label="Sections">
          <i className="logo" aria-hidden="true" />
          {NAV.map((n) => (
            <Link key={n.to} to={n.to} title={`${n.label} (g ${n.key})`} aria-label={n.label} activeOptions={{ exact: n.to === "/" }}>
              <svg viewBox="0 0 24 24" aria-hidden="true">{n.icon}</svg>
              {n.to === "/" && need ? <span className="badge" aria-label={`${need} need you`}>{need}</span> : null}
            </Link>
          ))}
        </nav>
        <main className="main">
          {snap.isError ? <div className="pad muted">Could not read the snapshot: {snap.error.message}</div> : s ? <Outlet /> : null}
        </main>
      </div>
      <div className="sbar">
        <span className={`sb ${live === "connected" ? "ok" : "bad"}`}>&#9679; {live === "connected" ? "connected" : live}</span>
        <span className="sb">{s?.repository ?? "no repository"}</span>
        <span className="sb">{online}/{s?.workers.length ?? 0} workers</span>
        <span className="sb">{working} working</span>
        <span className="grow" />
        <span className="sb">
          <kbd>&#8984;K</kbd>&nbsp;commands
        </span>
        <span className="sb">
          <kbd>g</kbd>&nbsp;<kbd>h</kbd>&nbsp;<kbd>m</kbd>&nbsp;<kbd>s</kbd>&nbsp;go to
        </span>
      </div>
      <Palette s={s} />
    </div>
  );
}

/** g then h, m or s: Home, Workers, Settings. Ignored while typing. */
function useGoKeys() {
  const navigate = useNavigate();
  useEffect(() => {
    let armed = 0;
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      if (e.metaKey || e.ctrlKey || e.altKey || el.closest("input, textarea, select, [contenteditable], .xterm")) return;
      if (e.key === "g") {
        armed = Date.now();
        return;
      }
      if (Date.now() - armed > 1500) return;
      armed = 0;
      const to = NAV.find((n) => n.key === e.key)?.to;
      if (to) void navigate({ to });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [navigate]);
}
