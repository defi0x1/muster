import { describe, expect, it } from "vitest";
import { forgeName, openPullRequestLabel, vaultLine } from "./status";
import type { VaultStatus } from "./gen/VaultStatus";

describe("forgeName", () => {
  it("says GitHub only for the GitHub forge", () => {
    expect(forgeName("github")).toBe("GitHub");
    expect(forgeName("fake")).toBe("Local forge");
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
