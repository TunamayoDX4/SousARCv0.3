import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: './tests/e2e',
  workers: 1,
  timeout: 240_000,
  use: { ignoreHTTPSErrors: true, headless: true },
  projects: [{ name: 'fjall' }, { name: 'postgresql' }],
})
