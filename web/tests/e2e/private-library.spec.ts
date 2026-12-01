import { test, expect, type Page } from '@playwright/test'
import { readFile, readdir } from 'node:fs/promises'
import { execFileSync } from 'node:child_process'
import { join } from 'node:path'
import { setTimeout as delay } from 'node:timers/promises'
import { startHarness } from './harness.ts'

type Method = 'webauthn' | 'ml-dsa-87'
type Challenge = {
  challenge_id: string
  method: Method
  nonce?: string
  purpose?: string
  publicKey?: any
}
async function api(page: Page, path: string, body?: object) {
  return page.evaluate(
    async ({ path, body }) => {
      const response = await fetch(
        '/api/v1/' + path,
        body === undefined
          ? {}
          : {
              method: 'POST',
              headers: {
                'content-type': 'application/json',
                'X-SousARC-CSRF': '1',
              },
              body: JSON.stringify(body),
            },
      )
      const contentType = response.headers.get('content-type') ?? ''
      const data =
        response.status === 204
          ? null
          : contentType.includes('json')
            ? await response.json()
            : Array.from(new Uint8Array(await response.arrayBuffer()))
      return { status: response.status, cache: response.headers.get('cache-control'), data }
    },
    { path, body },
  )
}
async function emailToken(dir: string, flow: string) {
  for (let i = 0; i < 120; i++) {
    for (const name of await readdir(dir)) {
      if (!name.endsWith('.eml')) continue
      const mail = await readFile(join(dir, name))
      const message = execFileSync(
        'python3',
        [
          '-c',
          `import sys,email,email.policy
m=email.message_from_binary_file(sys.stdin.buffer,policy=email.policy.default)
for p in m.walk():
 if p.get_content_type() in ('text/html','text/plain'): print(p.get_content())`,
        ],
        { input: mail, encoding: 'utf8' },
      )
      if (message.includes(flow)) {
        const m = /email_token=([A-Za-z0-9_-]{43})/.exec(message)
        if (m) return m[1]
      }
    }
    await delay(100)
  }
  throw Error('確認メールを受信できませんでした')
}
async function proof(
  page: Page,
  ch: Challenge,
  create: boolean,
  pin = '59461738',
) {
  return page.evaluate(
    async ({ ch, create, pin }) => {
      if (ch.method === 'webauthn') {
        const options = create
          ? PublicKeyCredential.parseCreationOptionsFromJSON(ch.publicKey)
          : PublicKeyCredential.parseRequestOptionsFromJSON(ch.publicKey)
        const c = (
          create
            ? await navigator.credentials.create({
                publicKey: options as PublicKeyCredentialCreationOptions,
              })
            : await navigator.credentials.get({
                publicKey: options as PublicKeyCredentialRequestOptions,
              })
        ) as PublicKeyCredential
        return { method: 'webauthn', credential: c.toJSON() }
      }
      const b64 = (bytes: ArrayBuffer) =>
        btoa(String.fromCharCode(...new Uint8Array(bytes)))
          .replaceAll('+', '-')
          .replaceAll('/', '_')
          .replaceAll('=', '')
      const state = window as unknown as { qaKey: CryptoKeyPair }
      const alg = 'ML-DSA-87'
      if (create)
        state.qaKey = (await crypto.subtle.generateKey(alg, true, [
          'sign',
          'verify',
        ])) as CryptoKeyPair
      const pk = await crypto.subtle.exportKey('spki', state.qaKey.publicKey)
      const data = new TextEncoder().encode(
        [
          'SousARC/auth/v1',
          location.origin,
          ch.purpose,
          ch.challenge_id,
          ch.nonce,
        ].join('\n'),
      )
      const signature = b64(
        await crypto.subtle.sign(alg, state.qaKey.privateKey, data),
      )
      return create
        ? { method: ch.method, public_key: b64(pk), signature, pin }
        : {
            method: ch.method,
            credential_id: b64(await crypto.subtle.digest('SHA-256', pk)),
            signature,
            pin,
          }
    },
    { ch, create, pin },
  )
}
async function enroll(page: Page, flow: string, method: Method) {
  const start = await api(page, 'auth/credentials/start', {
    flow_id: flow,
    method,
  })
  expect(start.status).toBe(200)
  return api(page, 'auth/credentials/finish', {
    challenge_id: start.data.challenge_id,
    proof: await proof(page, start.data, true),
  })
}
async function register(page: Page, dir: string, id: string, method: Method) {
  const start = await api(page, 'auth/register/start', {
    id,
    email: id + '@example.test',
    display_name: id,
  })
  expect(start.status).toBe(202)
  const flow = start.data.flow_id
  expect(
    (
      await api(page, 'auth/register/email', {
        flow_id: flow,
        email_token: await emailToken(dir, flow),
      })
    ).status,
  ).toBe(200)
  const result = await enroll(page, flow, method)
  expect(result.status).toBe(201)
  expect(new Set(result.data.recovery_codes).size).toBe(8)
  return result.data
}
async function authenticate(
  page: Page,
  id: string,
  method: Method,
  reauth = false,
  pin?: string,
) {
  const path = reauth ? 'auth/reauth/' : 'auth/login/'
  const ch = await api(
    page,
    path + 'start',
    reauth ? { method } : { id, method },
  )
  expect(ch.status).toBe(200)
  const body = {
    challenge_id: ch.data.challenge_id,
    proof: await proof(page, ch.data, false, pin),
  }
  return { result: await api(page, path + 'finish', body), body }
}
async function virtualKey(page: Page) {
  const session = await page.context().newCDPSession(page)
  await session.send('WebAuthn.enable')
  const { authenticatorId } = await session.send('WebAuthn.addVirtualAuthenticator', {
    options: {
      protocol: 'ctap2',
      transport: 'usb',
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  })
  return () => session.send('WebAuthn.removeVirtualAuthenticator', { authenticatorId })
}
test('登録・閲覧・隔離・復旧が同じ配信経路で成立する', async ({
  browser,
  page,
}, info) => {
  const h = await startHarness(info.project.name as 'postgresql' | 'fjall')
  const other = await browser.newContext({ ignoreHTTPSErrors: true })
  const outsider = await other.newPage()
  try {
    await page.goto(h.url)
    await outsider.goto(h.url)
    expect(await api(page, 'auth/login/start', { id: 'x'.repeat(128 * 1024) })).toEqual({
      status: 413, cache: 'no-store', data: { error: 'invalid_request' },
    })
    const removeOriginalKey = await virtualKey(page)
    const owner = await register(page, h.maildir, 'sprite-owner', 'webauthn')
    await h.seed('sprite-owner')
    await h.seed('sprite-owner')
    const prefix = 'search?q=' + encodeURIComponent('受け取る')
    const before = await api(page, prefix)
    expect(before.status).toBe(200)
    expect(before.data).not.toEqual([144])
    await h.reindex('sprite-owner')
    await h.restart(async () => {
      expect(await api(page, 'auth/me')).toEqual({
        status: 502, cache: 'no-store', data: { error: 'unavailable' },
      })
    })
    expect(await api(page, prefix)).toEqual(before)
    expect((await api(page, 'auth/me')).data.key).toBe(owner.user.key)
    const rejectedLogout = await page.evaluate(
      async () =>
        (
          await fetch('/api/v1/auth/logout', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: '{}',
          })
        ).status,
    )
    expect(rejectedLogout).toBe(403)
    expect((await api(outsider, 'workshops')).status).toBe(401)
    const money = '01a1cdde-1b0b-7fde-8102-7cfcf0df912f'
    expect((await api(outsider, 'documents/' + money)).status).toBe(401)
    await register(outsider, h.maildir, 'other-reader', 'ml-dsa-87')
    expect((await api(outsider, 'documents/' + money)).status).toBe(404)
    expect((await api(outsider, 'workshops')).data).toEqual([144])
    expect(
      (await api(outsider, 'search?q=' + encodeURIComponent('交換札'))).data,
    ).toEqual([144])
    const reauth = await authenticate(page, 'sprite-owner', 'webauthn', true)
    expect(reauth.result.status).toBe(200)
    expect(
      (await enroll(page, reauth.result.data.flow_id, 'ml-dsa-87')).status,
    ).toBe(200)
    expect((await api(page, 'auth/logout', {})).status).toBe(200)
    expect(
      (await authenticate(page, 'sprite-owner', 'ml-dsa-87', false, '10000000'))
        .result.status,
    ).toBe(401)
    const login = await authenticate(page, 'sprite-owner', 'ml-dsa-87')
    expect(login.result.status).toBe(200)
    expect((await api(page, 'auth/login/finish', login.body)).status).not.toBe(
      200,
    )
    const previousSession = await page.context().cookies()
    await page.context().clearCookies()
    const recovery = await api(page, 'auth/recovery/start', {
      id: 'sprite-owner',
    })
    const flow = recovery.data.flow_id
    expect(
      (
        await api(page, 'auth/recovery/email', {
          flow_id: flow,
          email: 'sprite-owner@example.test',
        })
      ).status,
    ).toBe(202)
    const verify = {
      flow_id: flow,
      email_token: await emailToken(h.maildir, flow),
      recovery_code: owner.recovery_codes[0],
    }
    const statuses = await Promise.all([
      api(page, 'auth/recovery/verify', verify),
      api(page, 'auth/recovery/verify', verify),
    ])
    expect(statuses.filter((x) => x.status === 200)).toHaveLength(1)
    expect((await api(page, 'documents/' + money)).status).toBe(401)
    await removeOriginalKey()
    await virtualKey(page)
    const replacement = await enroll(page, flow, 'webauthn')
    expect(replacement.status).toBe(200)
    expect(replacement.data.recovery_codes).toHaveLength(8)
    expect(replacement.data.recovery_codes).not.toEqual(owner.recovery_codes)
    expect((await api(page, 'documents/' + money)).status).toBe(200)
    await other.clearCookies()
    await other.addCookies(previousSession)
    expect((await api(outsider, 'auth/me')).status).toBe(401)
    expect((await api(outsider, 'documents/' + money)).status).toBe(401)
  } finally {
    await other.close()
    await h.close()
  }
})
