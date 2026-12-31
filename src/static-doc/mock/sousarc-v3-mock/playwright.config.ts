import { defineConfig, devices } from '@playwright/test'

const port = Number(process.env.SOUSARC_TEST_PORT ?? 5174)
if (!Number.isInteger(port) || port < 1 || port > 65535) {
  throw new Error('SOUSARC_TEST_PORTには1〜65535の整数を指定してください。')
}
const baseURL = `http://127.0.0.1:${port}`

export default defineConfig({
  testDir: './tests/browser',
  reporter: './tests/browser/reporter.ts',
  preserveOutput: 'never',
  use: {
    baseURL,
    trace: 'off', screenshot: 'off', video: 'off',
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } } }],
  webServer: {
    command: `npm run dev -- --host 127.0.0.1 --port ${port} --strictPort`,
    url: baseURL,
    stdout: 'ignore', stderr: 'ignore',
    reuseExistingServer: false,
  },
})
