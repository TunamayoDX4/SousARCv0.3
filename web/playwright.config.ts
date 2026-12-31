import { defineConfig } from '@playwright/test'

// Playwright 1.65 sets FORCE_COLOR=1 in workers, conflicting with inherited NO_COLOR.
// Preserve the reporter's no-color setting without passing the conflict to workers.
if (process.env.NO_COLOR) {
  process.env.FORCE_COLOR = '0'
  delete process.env.NO_COLOR
}

export default defineConfig({
  testDir: './tests/e2e',
  reporter: './tests/e2e/reporter.ts',
  preserveOutput: 'never',
  globalSetup: process.env.SOUSARC_TEST_CIMD_TUNNEL === '1' ? './tests/e2e/cimd-tunnel.ts' : undefined,
  workers: 1,
  timeout: 240_000,
  use: { ignoreHTTPSErrors: true, headless: true, trace: 'off', screenshot: 'off', video: 'off' },
  projects: [{ name: 'fjall' }, { name: 'postgresql' }],
})
