import { expect, test } from '@playwright/test'
import { account, button, heading } from './auth-helpers.ts'
import { startHarness } from './harness.ts'

test('原典の停止中は接続拒否を一度だけ表示し、再接続で公開設定も復旧する', async ({ page }, info) => {
  const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0], { emailDelivery: false })
  try {
    const alert = account(page).getByRole('alert')
    await harness.restart(async () => {
      const options = page.waitForResponse(harness.url + '/api/v1/auth/options')
      await page.goto(harness.url)
      expect((await options).status()).toBe(502)
      await expect(alert).toHaveCount(1)
      await expect(alert).toContainText('HTTP 502')
      await expect(alert).toContainText('原典サーバーへの接続が拒否されました')
      await expect(alert).toContainText('待受ポート')
      await expect(alert).not.toContainText('localhost')
    })

    await button(account(page), '再接続').click()
    await expect(heading(page, 'ログイン')).toBeVisible()
    await button(account(page), '新規登録').click()
    await expect(button(account(page), '認証器の登録へ')).toBeVisible()
    await expect(alert).toHaveCount(0)
  } finally {
    await harness.close()
  }
})
