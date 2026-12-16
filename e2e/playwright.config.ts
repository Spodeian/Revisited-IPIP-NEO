import { defineConfig, devices } from "@playwright/test";

// trunk serve builds the site and serves it as deployed. tools/local-ci.sh gives each run on this
// machine its own port, so that a run never tests a server another one started.
const port = Number(process.env.E2E_PORT ?? 8788);
const checking = !!(process.env.CI || process.env.E2E_PORT);

export default defineConfig({
  testDir: "tests",
  // One browser at a time: several software-rendered egui canvases starve each other and time out.
  workers: 1,
  timeout: 60_000,
  forbidOnly: checking,
  use: { baseURL: `http://127.0.0.1:${port}`, trace: "retain-on-failure" },
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
  webServer: {
    command: `trunk serve --release --no-autoreload --address 127.0.0.1 --port ${port}`,
    cwd: "..",
    url: `http://127.0.0.1:${port}/`,
    timeout: 600_000,
    reuseExistingServer: !checking,
  },
});
