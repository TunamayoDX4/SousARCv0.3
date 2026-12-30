import { fileURLToPath } from 'node:url'
import { defineConfig } from '@playwright/test'
import base from '../../playwright.config.ts'

const port = Number(process.env.SOUSARC_TEST_PORT ?? 5182)
const baseURL = `http://127.0.0.1:${port}`

export default defineConfig({
  ...base,
  reporter: './reporter.ts',
  testDir: '.',
  testMatch: 'implementation-review.spec.ts',
  use: { ...base.use, baseURL },
  webServer: {
    stdout: 'ignore', stderr: 'ignore',
    command: `npm run preview -- --host 127.0.0.1 --port ${port} --strictPort`,
    cwd: fileURLToPath(new URL('../..', import.meta.url)),
    url: baseURL,
    reuseExistingServer: false,
  },
})
