import { describe, expect, it } from "vitest";
import { paletteItems } from "./palette";
import type { Snapshot } from "./gen/Snapshot";

const s = {
  tasks: [{ id: "t-ab12cd", title: "coder: feature.txt" }],
  workers: [{ id: "w-1", name: "reviewer" }],
} as unknown as Snapshot;

describe("paletteItems", () => {
  it("lists pages, actions, tasks and workers, at most 10", () => {
    const all = paletteItems(s, "");
    expect(all.map((x) => x.label)).toContain("Add a worker");
    expect(all.find((x) => x.group === "Task")?.to).toBe("/tasks/t-ab12cd");
    expect(all.find((x) => x.group === "Worker")?.to).toBe("/workers/w-1");
    expect(all.length).toBeLessThanOrEqual(10);
  });
  it("filters on the group and the label, ignoring case", () => {
    expect(paletteItems(s, "FEATURE").map((x) => x.to)).toEqual(["/tasks/t-ab12cd"]);
    expect(paletteItems(s, "worker").map((x) => x.label)).toEqual(["Workers", "Add a worker", "reviewer"]);
    expect(paletteItems(s, "theme")[0].action).toBe("theme");
    expect(paletteItems(s, "nothing like this")).toEqual([]);
  });
});
