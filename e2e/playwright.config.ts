// e2e suite: Chromium only, WebGL through SwiftShader, against a static
// release build with the `test-hooks` feature (`npm run build`).
// See docs/features/testing.md.
import { defineConfig, devices } from '@playwright/test';

const port = 4173;

export default defineConfig({
  testDir: './tests',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['github'], ['list']] : 'list',
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    viewport: { width: 1280, height: 800 },
    trace: 'retain-on-failure',
  },
  projects: [
    {
      name: 'chromium',
      use: {
        ...devices['Desktop Chrome'],
        viewport: { width: 1280, height: 800 },
        launchOptions: { args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] },
      },
    },
  ],
  webServer: {
    command: `node serve.mjs ../crates/app/dist-e2e ${port}`,
    url: `http://127.0.0.1:${port}/graphs/index.json`,
    reuseExistingServer: !process.env.CI,
  },
});
