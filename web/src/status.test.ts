import { describe, expect, it } from "vitest";
import { forgeName, loginInEffect, openPullRequestLabel, taskDetail, vaultLine } from "./status";
import type { Task } from "./gen/Task";
import type { Worker } from "./gen/Worker";
import type { VaultStatus } from "./gen/VaultStatus";

describe("taskDetail", () => {
  it("tells a pause by the person from a pause by sleep", () => {
    const t = { status: "paused", pull_request: null } as unknown as Task;
    const w = (state: string) => ({ state }) as unknown as Worker;
    expect(taskDetail(t, w("ready"))).toBe("paused by you");
    expect(taskDetail(t, w("working"))).toBe("paused by you");
    expect(taskDetail(t, w("asleep"))).toBe("paused, will resume");
    expect(taskDetail(t, w("offline"))).toBe("paused, will resume");
  });
});

describe("loginInEffect", () => {
  const vault = (present: boolean, days_left: number | null) =>
    ({ present, days_left, expires_ms: null, sign_in_again: false }) as VaultStatus;
  it("says the worker's own login until the website can lend one", () => {
    expect(loginInEffect("broker_proxy", undefined)).toBe("The login already on this worker (the website has no login to lend yet)");
    expect(loginInEffect("broker_proxy", vault(false, null))).toContain("no login to lend yet");
    expect(loginInEffect("broker_env", vault(true, 0))).toContain("no login to lend yet");
    expect(loginInEffect("broker_proxy", vault(true, 30))).toBe("From the website, through the broker (default)");
    expect(loginInEffect("own", vault(true, 30))).toBe("The login already on this worker");
  });
});

describe("forgeName", () => {
  it("says GitHub only for the GitHub forge", () => {
    expect(forgeName("github")).toBe("GitHub");
    expect(forgeName("fake")).toBe("the local forge");
  });
});

describe("openPullRequestLabel", () => {
  it("names GitHub only for the GitHub forge", () => {
    expect(openPullRequestLabel("github")).toBe("Open on GitHub");
    expect(openPullRequestLabel("fake")).toBe("Open pull request");
    expect(openPullRequestLabel(undefined)).toBe("Open pull request");
  });
});

describe("vaultLine", () => {
  const v = (o: Partial<VaultStatus>): VaultStatus => ({ present: true, expires_ms: 1, days_left: 300, sign_in_again: false, ...o });
  it("says when nothing is stored", () => {
    expect(vaultLine(v({ present: false, expires_ms: null, days_left: null }))).toMatch(/^Not set up/);
  });
  it("counts days and asks to sign in again in the last week", () => {
    expect(vaultLine(v({}))).toBe("Ends in 300 days.");
    expect(vaultLine(v({ days_left: 1, sign_in_again: true }))).toBe("Ends in 1 day. Sign in again.");
    expect(vaultLine(v({ days_left: -2, sign_in_again: true }))).toMatch(/^Ended/);
  });
});
