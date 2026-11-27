// The command palette's items (spec: Keyboard and chat; prototype palItems): go to a page, open
// a task or worker, add a worker, ask the communicator, switch theme.
import type { Snapshot } from "./gen/Snapshot";

export type PalItem = {
  group: "Go to" | "Do" | "Task" | "Worker";
  label: string;
  keys?: string;
  /** A route to open; or an action the palette runs. */
  to?: string;
  action?: "ask" | "theme";
};

export function paletteItems(s: Snapshot | undefined, query: string): PalItem[] {
  const items: PalItem[] = [
    { group: "Go to", label: "Home", keys: "g h", to: "/" },
    { group: "Go to", label: "Workers", keys: "g m", to: "/workers" },
    { group: "Go to", label: "Settings", keys: "g s", to: "/settings" },
    { group: "Do", label: "Ask the communicator something", action: "ask" },
    { group: "Do", label: "Add a worker", to: "/workers/add" },
    { group: "Do", label: "Switch light / dark theme", action: "theme" },
  ];
  for (const t of s?.tasks ?? []) items.push({ group: "Task", label: `${t.id}  ${t.title}`, to: `/tasks/${t.id}` });
  for (const w of s?.workers ?? []) items.push({ group: "Worker", label: w.name, to: `/workers/${w.id}` });
  const q = query.trim().toLowerCase();
  return items.filter((x) => !q || `${x.group} ${x.label}`.toLowerCase().includes(q)).slice(0, 10);
}
