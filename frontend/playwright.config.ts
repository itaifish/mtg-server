import { defineConfig } from '@playwright/test';

const SERVER_URL = process.env.E2E_SERVER_URL ?? 'http://localhost:13734';
const VITE_PORT = Number(process.env.E2E_VITE_PORT ?? 5173);
const BASE_URL = `http://localhost:${VITE_PORT}`;

export default defineConfig({
  testDir: './e2e',
  testMatch: '**/*.e2e.ts',
  outputDir: './e2e/test-results',
  timeout: 600_000,
  expect: { timeout: 15_000 },
  fullyParallel: false,
  workers: 1,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI
    ? [['list'], ['html', { open: 'never', outputFolder: './e2e/playwright-report' }]]
    : 'list',
  use: {
    baseURL: BASE_URL,
    actionTimeout: 15_000,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
  },
  projects: [{ name: 'chromium', use: { browserName: 'chromium' } }],
  webServer: {
    // The page calls the game server through the proxy of the Vite dev server,
    // because the game server sends no CORS headers.
    command: `npm run dev -- --port ${VITE_PORT}`,
    url: BASE_URL,
    reuseExistingServer: !process.env.CI,
    env: { VITE_API_URL: SERVER_URL },
    timeout: 60_000,
  },
});
