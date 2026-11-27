import { useEffect, useRef, useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import type { Snapshot } from "../gen/Snapshot";
import { paletteItems, type PalItem } from "../palette";
import { setTheme } from "./Settings";

/** Cmd or Ctrl and K: go to a page, open a task or worker, add a worker, switch theme. */
export function Palette({ s }: { s: Snapshot | undefined }) {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const [sel, setSel] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const navigate = useNavigate();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setOpen((o) => !o);
        setQ("");
        setSel(0);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  useEffect(() => {
    if (open) input.current?.focus();
  }, [open]);
  if (!open) return null;

  const items = paletteItems(s, q);
  const at = Math.min(sel, Math.max(0, items.length - 1));
  const run = (x: PalItem | undefined) => {
    if (!x) return;
    setOpen(false);
    if (x.action === "theme") setTheme(!document.documentElement.classList.contains("light"));
    else if (x.action === "ask") {
      void navigate({ to: "/" });
      setTimeout(() => document.querySelector<HTMLInputElement>('[aria-label="Ask the communicator"]')?.focus(), 60);
    } else if (x.to) void navigate({ to: x.to });
  };
  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") setOpen(false);
    else if (e.key === "ArrowDown") setSel((at + 1) % Math.max(items.length, 1));
    else if (e.key === "ArrowUp") setSel((at - 1 + items.length) % Math.max(items.length, 1));
    else if (e.key === "Enter") run(items[at]);
    else return;
    e.preventDefault();
  };
  return (
    <div className="overlay palov">
      <div className="scrim" onClick={() => setOpen(false)} />
      <div className="pal" role="dialog" aria-label="Command palette" onKeyDown={onKey}>
        <div className="palq">
          <span className="pp">&gt;</span>
          <input ref={input} type="text" value={q} aria-label="Command" placeholder="Type a command or search tasks, workers, pages" autoComplete="off"
            onChange={(e) => { setQ(e.target.value); setSel(0); }} />
        </div>
        <div className="palist" role="listbox" aria-label="Commands">
          {items.length ? items.map((x, i) => (
            <button key={`${x.group}-${x.label}`} className="pali" role="option" aria-selected={i === at} onMouseEnter={() => setSel(i)} onClick={() => run(x)}>
              <span className="plg">{x.group}</span>
              <span className="ell">{x.label}</span>
              {x.keys ? <kbd>{x.keys}</kbd> : null}
            </button>
          )) : <div className="muted s" style={{ padding: 14 }}>No match.</div>}
        </div>
        <div className="palfoot">
          <span><kbd>&uarr;</kbd><kbd>&darr;</kbd> move</span>
          <span><kbd>&crarr;</kbd> run</span>
          <span><kbd>esc</kbd> close</span>
        </div>
      </div>
    </div>
  );
}
