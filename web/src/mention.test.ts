import { describe, expect, it } from "vitest";
import { completeMention, mentionOptions, mentionQuery, parseMention } from "./mention";
import { snapshot, task, worker } from "./fixtures";

const s = snapshot({
  workers: [worker(), worker({ id: "w-2", name: "macbook-air", state: "asleep" })],
  tasks: [task()],
  sessions: [
    { id: "s-1", task: "t-101", worker: "w-1", parent: null, communicator: false, state: "working", controlled: false, started_ms: 0 },
    { id: "s-0", task: null, worker: "w-1", parent: null, communicator: true, state: "idle", controlled: false, started_ms: 0 },
  ],
});

describe("mentionQuery", () => {
  it("finds the partial name after @", () => {
    expect(mentionQuery("@off")).toBe("off");
    expect(mentionQuery("ask @")).toBe("");
    expect(mentionQuery("hello")).toBeNull();
    expect(mentionQuery("@office-pc hi")).toBeNull();
    expect(mentionQuery("me@x")).toBeNull();
  });
});

describe("mentionOptions", () => {
  it("lists workers and sessions, not the communicator", () => {
    expect(mentionOptions(s, "").map((o) => o.value)).toEqual(["office-pc", "macbook-air", "t-101"]);
  });
  it("filters by prefix, case-insensitive", () => {
    expect(mentionOptions(s, "MAC").map((o) => o.value)).toEqual(["macbook-air"]);
    expect(mentionOptions(s, "t-").map((o) => o.kind)).toEqual(["session"]);
  });
  it("shows the state word", () => {
    expect(mentionOptions(s, "mac")[0].sub).toContain("asleep");
  });
});

describe("completeMention and parseMention", () => {
  it("completes the trailing mention", () => {
    expect(completeMention("@of", "office-pc")).toBe("@office-pc ");
    expect(completeMention("tell @t", "t-101")).toBe("tell @t-101 ");
  });
  it("parses the target and the text", () => {
    expect(parseMention("@office-pc what are you doing?")).toEqual({ target: "office-pc", body: "what are you doing?" });
    expect(parseMention("fix the test").target).toBeNull();
  });
});
