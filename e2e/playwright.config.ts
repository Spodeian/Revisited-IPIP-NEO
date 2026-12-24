import { defineConfig, devices } from "@playwright/test";

// `xtask build` then `xtask serve` serve the site as deployed. tools/local-ci.sh gives each run on
// this machine its own port, so that a run never tests a server another one started.
const port = Number(process.env.E2E_PORT ?? 8788);
const checking = !!(process.env.CI || process.env.E2E_PORT);

export default defineConfig({
  testDir: "tests",
  fullyParallel: true,
  forbidOnly: checking,
  use: { baseURL: `http://127.0.0.1:${port}`, trace: "retain-on-failure" },
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
  webServer: {
    command: `cargo run -q -p xtask -- build --env preview --skip-check && npx --yes wrangler@4 dev --env preview --ip 127.0.0.1 --port ${port}`,
    cwd: "..",
    url: `http://127.0.0.1:${port}/`,
    timeout: 900_000,
    reuseExistingServer: !checking,
  },
});
