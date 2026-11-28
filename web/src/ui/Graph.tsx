import type { ReactNode } from "react";
import type { Snapshot } from "../gen/Snapshot";
import type { ForgeKind } from "../gen/ForgeKind";
import { forgeName } from "../status";

/** Port of meshHero() from docs/product/prototype/proto3.js: you, the communicator and the broker, the workers with their sessions, GitHub. */
export function Graph({ s, forge, onTask, onWorker }: { s: Snapshot; forge?: ForgeKind; onTask: (id: string) => void; onWorker: (id: string) => void }) {
  const where = forgeName(forge);
  const ws = s.workers.slice(0, 6);
  const n = Math.max(ws.length, 1);
  const act = ws.map((w) => s.sessions.filter((x) => x.worker === w.id && !x.communicator && x.state !== "ended").slice(0, 3));
  const hs = ws.map((_, i) => Math.max(60, 34 + act[i].length * 26 + (act[i].length ? 12 : 0)));
  const tot = hs.reduce((a, b) => a + b, 0) + Math.max(0, n - 1) * 12;
  const H = Math.max(340, tot + 40);
  const cy = Math.round(H / 2);
  const tops: number[] = [];
  let yc = (H - tot) / 2;
  for (const h of hs) {
    tops.push(yc);
    yc += h + 12;
  }
  const CX = 84, CW = 190, WX = 338, WW = 172, GX = 574, conY = 28, coreY = H - 14 - 52;
  const comm = s.sessions.find((x) => x.communicator && x.state !== "ended");
  const commOn = comm?.state === "working";
  const out: ReactNode[] = [];
  let k = 0;

  const cv = (x1: number, y1: number, x2: number, y2: number, cls: string, on: boolean) => {
    const mx = (x1 + x2) / 2;
    const d = `M${x1} ${y1} C${mx} ${y1} ${mx} ${y2} ${x2} ${y2}`;
    out.push(<path key={k++} className={`pedge ${cls}${on ? " on" : ""}`} d={d} />);
    if (on)
      out.push(
        <circle key={k++} r="4" style={{ fill: "var(--accent)" }}>
          <animateMotion dur="1.4s" repeatCount="indefinite" path={d} />
        </circle>,
      );
  };
  const node = (x: number, y: number, w: number, h: number, t: string, sub: string, cls: string) => (
    <g key={k++} className={`pnode ${cls}`}>
      <rect x={x} y={y} width={w} height={h} rx="9" />
      <text x={x + w / 2} y={y + h / 2 - (sub ? 3 : -5)} textAnchor="middle" style={{ fontSize: 13 }}>{t}</text>
      {sub ? <text className="sub" x={x + w / 2} y={y + h / 2 + 12} textAnchor="middle" style={{ fontSize: 10 }}>{sub}</text> : null}
    </g>
  );

  out.push(
    <rect key={k++} x={CX} y={4} width={CW} height={H - 8} rx="14" fill="none" stroke="var(--border-1)" strokeDasharray="4 4" />,
    <text key={k++} className="gtxt" x={CX + 12} y={19} style={{ fontSize: 10, letterSpacing: ".08em" }}>BROKER · WEBSITE</text>,
  );
  cv(64, cy, CX + 14, conY + 26, "", false);
  cv(CX + CW / 2, conY + 52, CX + CW / 2, coreY, "", commOn);
  ws.forEach((w, i) => {
    const y = tops[i] + hs[i] / 2;
    const away = w.state === "asleep" || w.state === "offline";
    cv(CX + CW, coreY + 26, WX, y, away ? "dir" : "", w.state === "working");
  });
  const gy = cy, by = H + 4;
  out.push(
    <path key={k++} className="pedge" d={`M${CX + CW / 2} ${coreY + 52} L${CX + CW / 2} ${by} L${GX + 35} ${by} L${GX + 35} ${gy + 24}`} />,
    <text key={k++} className="gtxt" x={(CX + CW / 2 + GX + 35) / 2} y={by - 5} textAnchor="middle" style={{ fontSize: 10 }}>
      code pushed to {where} by the broker (Git proxy)
    </text>,
  );

  out.push(node(0, cy - 26, 64, 52, "You", "browser", ""));
  out.push(node(CX + 14, conY, CW - 28, 52, "Communicator", comm ? "main session" : "not started", "con"));
  out.push(node(CX + 14, coreY, CW - 28, 52, "Broker", "relay · policy · audit", "hub"));

  ws.forEach((w, i) => {
    const top = tops[i], h = hs[i], sess = act[i];
    const away = w.state === "asleep" || w.state === "offline";
    const need = sess.some((x) => x.state === "needs_you");
    out.push(
      <g key={k++} className={`pnode ${away ? "off" : need ? "need" : ""}`}>
        <rect x={WX} y={top} width={WW} height={h} rx="9" />
        <g className="glink" role="link" tabIndex={0} aria-label={`Open worker ${w.name}`} onClick={() => onWorker(w.id)} onKeyDown={(e) => e.key === "Enter" && onWorker(w.id)}>
          <text x={WX + 12} y={top + 20} style={{ fontSize: 13 }}>
            {w.name}
            {w.role ? <tspan className="sub" style={{ fontSize: 10, fontWeight: 400 }}> · {w.role}</tspan> : null}
          </text>
        </g>
        {away || !sess.length ? (
          <text className="sub" x={WX + 12} y={top + 38} style={{ fontSize: 10 }}>
            {(away ? w.state : "idle") + " · " + (w.folder.length > 16 ? "…" + w.folder.slice(-15) : w.folder)}
          </text>
        ) : null}
        {sess.map((x, j) => {
          const ry = top + 34 + j * 26;
          const task = s.tasks.find((t) => t.id === x.task);
          const label = task ? `${task.id} ${task.title}` : x.id;
          const col = x.state === "needs_you" ? "var(--st-needs)" : "var(--accent)";
          return (
            <g key={x.id} className={task ? "glink" : ""} role={task ? "link" : undefined} tabIndex={task ? 0 : undefined}
              onClick={() => task && onTask(task.id)} onKeyDown={(e) => task && e.key === "Enter" && onTask(task.id)}>
              <rect x={WX + 6} y={ry - 11} width={WW - 12} height={24} rx="5" style={{ fill: "transparent", stroke: "none" }} />
              <circle cx={WX + 16} cy={ry - 1} r="3.5" style={{ fill: col }} />
              <text x={WX + 26} y={ry + 2} style={{ fontSize: 10, fontWeight: 500 }}>{label.length > 18 ? label.slice(0, 17) + "…" : label}</text>
              <text x={WX + WW - 12} y={ry + 2} textAnchor="end" style={{ fontSize: 9, fontWeight: 600, fill: "var(--text-2)" }}>C</text>
            </g>
          );
        })}
      </g>,
    );
  });
  if (!ws.length) out.push(node(WX, cy - 30, WW, 60, "No workers yet", "add one in Workers", "off"));
  out.push(node(GX, gy - 24, 70, 48, forge === "github" ? "GitHub" : "Forge", s.repository ? (forge === "github" ? "connected" : "local") : "not linked", s.repository ? "" : "off"));

  return (
    <div className="diagbox">
      <svg viewBox={`0 0 646 ${H + 12}`} role="img" aria-label={`Graph: you, the communicator and the broker, the workers with their agent sessions, and ${where}`}>
        {out}
      </svg>
    </div>
  );
}
