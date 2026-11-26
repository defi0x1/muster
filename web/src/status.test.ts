import { describe, expect, it } from "vitest";
import { openPullRequestLabel } from "./status";

describe("openPullRequestLabel", () => {
  it("names GitHub only for the GitHub forge", () => {
    expect(openPullRequestLabel("github")).toBe("Open on GitHub");
    expect(openPullRequestLabel("fake")).toBe("Open pull request");
    expect(openPullRequestLabel(undefined)).toBe("Open pull request");
  });
});
