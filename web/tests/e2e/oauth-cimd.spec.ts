import { expect } from '@playwright/test'
import { createHash, randomBytes } from 'node:crypto'
import { once } from 'node:events'
import { createServer } from 'node:http'
import { book, test } from './editor-library.ts'

const clientId = process.env.SOUSARC_TEST_CIMD_URL
test.skip(!clientId, '公開HTTPSのCIMDにHTTPループバックの戻り先を登録した場合に実行')
test.use({ trace: 'off', screenshot: 'off', video: 'off' })

test('公開CIMDを初回取得し、同意・コード交換・更新・所有者による失効を実行する', async ({ page, library, playwright }) => {
  const callbackPath = process.env.SOUSARC_TEST_CIMD_CALLBACK_PATH ?? '/'
  const state = randomBytes(32).toString('base64url')
  const verifier = randomBytes(32).toString('base64url')
  const listener = createServer()
  listener.listen(0, '127.0.0.1')
  await once(listener, 'listening')
  const client = await playwright.request.newContext({ baseURL: library.url, ignoreHTTPSErrors: true })
  try {
    const address = listener.address()
    if (!address || typeof address === 'string') throw Error('コールバックポートを取得できません')
    const redirect = `http://127.0.0.1:${address.port}${callbackPath}`
    const callback = new Promise<URL>(resolve => listener.on('request', (req, res) => {
      const url = new URL(req.url ?? '/', redirect)
      res.writeHead(200, { 'Content-Type': 'text/plain', 'Cache-Control': 'no-store' }).end('SousARC')
      if (url.pathname === callbackPath && url.searchParams.has('code')) resolve(url)
    }))
    const resource = library.url + '/api/v1/external'
    const query = new URLSearchParams({ response_type: 'code', client_id: clientId!, redirect_uri: redirect,
      code_challenge: createHash('sha256').update(verifier).digest('base64url'), code_challenge_method: 'S256',
      scope: 'documents:read', resource, state })
    await page.goto(library.url + '/oauth/authorize?' + query)
    await page.getByLabel('対象の種類').selectOption('book')
    await page.getByLabel('対象の UUID').fill(book.key)
    await page.getByRole('button', { name: 'この対象へのアクセスを許可' }).click()
    const params = (await callback).searchParams
    expect(params.get('iss')).toBe(library.url)
    expect(params.get('state') === state).toBe(true)
    const exchange = await client.post('/oauth/token', { form: { grant_type: 'authorization_code',
      code: params.get('code')!, code_verifier: verifier, client_id: clientId!, redirect_uri: redirect, resource } })
    expect(exchange.status()).toBe(200)
    const pair = await exchange.json()
    const headers = (token: string) => ({ Authorization: 'Bearer ' + token })
    const resolveBook = await client.post(resource + '/handles', { headers: headers(pair.access_token), data: { key: book.key } })
    expect(resolveBook.status()).toBe(200)
    const metadata = resource + '/documents/' + (await resolveBook.json()).handle + '/metadata'
    expect((await client.get(metadata, { headers: headers(pair.access_token) })).status()).toBe(200)
    expect((await client.post('/api/v1/mcp', { headers: headers(pair.access_token), data: { jsonrpc: '2.0', id: 1, method: 'ping' } })).status()).toBe(401)

    const rotate = await client.post('/oauth/token', { form: { grant_type: 'refresh_token', refresh_token: pair.refresh_token, client_id: clientId!, resource } })
    expect(rotate.status()).toBe(200)
    const updated = await rotate.json()
    expect((await client.get(metadata, { headers: headers(pair.access_token) })).status()).toBe(401)
    expect((await client.get(metadata, { headers: headers(updated.access_token) })).status()).toBe(200)
    const grantsPath = library.url + '/api/v1/auth/oauth-grants'
    const list = await page.request.get(grantsPath)
    expect(list.status()).toBe(200)
    const grants: { id: string; client_id: string }[] = (await list.json()).grants
    const grant = grants.find(g => g.client_id === clientId)
    expect(grant).toBeDefined()
    const revoked = await page.request.delete(grantsPath + '/' + grant!.id, {
      headers: { Origin: library.url, 'X-SousARC-CSRF': '1' },
    })
    expect(revoked.status()).toBe(204)
    expect((await client.get(metadata, { headers: headers(updated.access_token) })).status()).toBe(401)
    expect((await client.post('/oauth/token', { form: { grant_type: 'refresh_token', refresh_token: updated.refresh_token, client_id: clientId!, resource } })).status()).toBe(400)
  } finally {
    await client.dispose()
    listener.closeAllConnections()
    listener.close()
  }
})
