import { expect, test, type Route } from '@playwright/test'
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

const unavailable = { status: 502, headers: { 'X-SousARC-Upstream-Error': 'dns' }, json: { error: 'unavailable' } }
const signedOut = { status: 401, json: { error: 'unauthenticated' } }
const withMail = { json: { email_delivery_enabled: true, api_verifier_protocols: ['http'] } }
const withoutMail = { json: { email_delivery_enabled: false, api_verifier_protocols: [] } }

// 両方の要求が届くまで応答を返さず、直列化や再取得漏れも検出する。
const controlled = test.extend<{ session: {
  me: Route[]
  options: Route[]
  expectCalls: (me: number, options: number) => Promise<void>
} }>({
  session: async ({ page }, use, info) => {
    const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0], { emailDelivery: false })
    try {
      const me: Route[] = []
      const options: Route[] = []
      await page.route(harness.url + '/api/v1/auth/me', route => { me.push(route) })
      await page.route(harness.url + '/api/v1/auth/options', route => { options.push(route) })
      await page.goto(harness.url)
      await use({
        me, options,
        expectCalls: async (users, settings) => {
          await expect.poll(() => [me.length, options.length]).toEqual([users, settings])
        },
      })
    } finally {
      await harness.close()
    }
  },
})

for (const latestSucceeds of [true, false]) {
  const order = latestSucceeds ? '古い失敗と新しい成功' : '古い成功と新しい失敗'
  controlled(`初回の公開設定が遅れても再接続後の結果を保つ（${order}）`, async ({ page, session }) => {
    const { me, options, expectCalls } = session
    const form = account(page)
    const retry = button(form, '設定を再取得')
    const alert = form.getByRole('alert')
    await expectCalls(1, 1)
    await me[0].fulfill(unavailable)
    await button(form, '再接続').click()
    await expectCalls(2, 2)
    await me[1].fulfill(signedOut)
    await expect(heading(page, 'ログイン')).toBeVisible()
    await expect(form.getByLabel('利用者 ID')).toBeEditable()
    await expect(button(form, 'ログイン')).toBeEnabled()
    await button(form, '新規登録').click()
    await expect(form.getByText('メール配送の設定を確認しています。')).toBeVisible()
    await options[1].fulfill(latestSucceeds ? withoutMail : unavailable)
    const enter = button(form, '認証器の登録へ')
    await expect(latestSucceeds ? enter : retry).toBeVisible()

    // 中止済みの初回要求の response イベントは待たない。古い結果の反映は単体試験でも検査する。
    await options[0].fulfill(latestSucceeds ? unavailable : withoutMail)
    if (latestSucceeds) {
      await expect(enter).toBeEnabled()
      await expect(retry).toHaveCount(0)
    } else {
      await expect(alert).toContainText('HTTP 502')
      await expect(alert).toContainText('名前を解決できません')
      await retry.click()
      await expectCalls(2, 3)
      await expect(form.getByText('メール配送の設定を確認しています。')).toBeVisible()
      await options[2].fulfill(withMail)
      await expect(form.getByLabel('メールアドレス')).toBeEditable()
      await expect(button(form, '確認メールを送信')).toBeEnabled()
    }
    await expect(alert).toHaveCount(0)
    await expectCalls(2, latestSucceeds ? 2 : 3)
  })
}

controlled('再接続を繰り返してもログイン状態の障害は一度だけ表示し、復旧方式は最新の設定に従う', async ({ page, session }) => {
  const { me, options, expectCalls } = session
  const form = account(page)
  const reconnect = button(form, '再接続')
  for (const index of [0, 1]) {
    await expectCalls(index + 1, index + 1)
    await options[index].fulfill(index === 0 ? unavailable : withMail)
    await me[index].fulfill(unavailable)
    const alert = form.getByRole('alert')
    await expect(alert).toHaveCount(1)
    await expect(alert).toContainText('HTTP 502')
    await expect(reconnect).toHaveCount(1)
    await reconnect.click()
  }
  await expectCalls(3, 3)
  await me[2].fulfill(signedOut)
  await button(form, 'アカウントを復旧').click()
  await expect(form.getByText('メール配送の設定を確認しています。')).toBeVisible()
  await expect(button(form, '復旧を開始')).toHaveCount(0)
  await options[2].fulfill(withoutMail)
  await expect(button(form, '復旧を開始')).toBeEnabled()
  await expect(form.getByText('メール配送は停止中です。', { exact: false })).toBeVisible()
  await expect(form.getByRole('radio')).toHaveCount(0)
})

controlled('登録失敗に伴う自動再取得と手動再取得で入力を保ち、登録を再送しない', async ({ page, session }) => {
  const { me, options, expectCalls } = session
  const form = account(page)
  let submissions = 0
  await page.route('**/api/v1/auth/register/start', route => {
    submissions++
    return route.fulfill({ status: 400, json: { error: 'invalid_request' } })
  })
  await expectCalls(1, 1)
  await me[0].fulfill(signedOut)
  await options[0].fulfill(withMail)
  await button(form, '新規登録').click()
  await form.getByLabel('利用者 ID').fill('mio')
  await form.getByLabel('表示名').fill('澪')
  await form.getByLabel('メールアドレス').fill('mio@example.test')
  await button(form, '確認メールを送信').click()
  await expectCalls(1, 2)
  await expect(form.getByText('メール配送の設定を確認しています。')).toBeVisible()
  await expect(button(form, 'ログインに戻る')).toBeEnabled()
  await options[1].fulfill(unavailable)
  await button(form, '設定を再取得').click()
  await expectCalls(1, 3)
  await options[2].fulfill(withMail)
  await expect(button(form, '確認メールを送信')).toBeEnabled()
  await expect(form.getByLabel('利用者 ID')).toHaveValue('mio')
  await expect(form.getByLabel('表示名')).toHaveValue('澪')
  await expect(form.getByLabel('メールアドレス')).toHaveValue('mio@example.test')
  expect(submissions).toBe(1)
})

controlled('復旧メール送信の失敗後も設定だけを更新し、手順とメールアドレスを保つ', async ({ page, session }) => {
  const { me, options, expectCalls } = session
  const form = account(page)
  let sends = 0
  await page.route('**/api/v1/auth/recovery/start', route => route.fulfill({ json: {
    flow_id: 'a'.repeat(43), next_step: 'recovery_email', email_hint: 'm***@example.test',
  } }))
  await page.route('**/api/v1/auth/recovery/email', route => {
    sends++
    return route.fulfill({ status: 503, json: { error: 'unavailable' } })
  })
  await expectCalls(1, 1)
  await me[0].fulfill(signedOut)
  await options[0].fulfill(withMail)
  await button(form, 'アカウントを復旧').click()
  await form.getByLabel('利用者 ID').fill('mio')
  await expect(form.getByLabel('メールと復旧コード')).toBeChecked()
  await button(form, '復旧を開始').click()
  const email = form.getByLabel('メールアドレス')
  await email.fill('mio@example.test')
  await button(form, '復旧メールを送信').click()
  await expectCalls(1, 2)
  await expect(button(form, '受信済みの確認値を入力')).toBeEnabled()
  await options[1].fulfill(withMail)
  await expect(button(form, '復旧メールを送信')).toBeEnabled()
  await expect(email).toHaveValue('mio@example.test')
  expect(sends).toBe(1)
})
