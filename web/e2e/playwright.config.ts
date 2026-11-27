// Started by `cargo xtask e2e`, which runs Muster first and passes MUSTER_URL and E2E_DIR.
import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: ".",
  testMatch: "*.e2e.ts",
  timeout: 10 * 60_000,
  workers: 1,
  reporter: [["line"]],
  expect: { timeout: 15_000 },
  use: {
    baseURL: process.env.MUSTER_URL,
    // The installed Google Chrome, headless, with a fresh profile: no browser download.
    channel: process.env.E2E_CHANNEL ?? "chrome",
    headless: true,
    viewport: { width: 1440, height: 900 },
    // A failing step must not eat the whole run.
    actionTimeout: 30_000,
    navigationTimeout: 30_000,
  },
});
