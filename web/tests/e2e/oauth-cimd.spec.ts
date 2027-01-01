import { expect, type APIRequestContext, type Page } from '@playwright/test'
import { createHash, randomBytes } from 'node:crypto'
import { once } from 'node:events'
import { createServer } from 'node:http'
import { setTimeout as delay } from 'node:timers/promises'
import { book, test } from './editor-library.ts'
import { seedImageDocument } from './document-resource-fixture.ts'
import { startHarness } from './harness.ts'

const tunnel = process.env.SOUSARC_TEST_CIMD_TUNNEL === '1'
const callbackPath = process.env.SOUSARC_TEST_CIMD_CALLBACK_PATH || '/'
test.use({ trace: 'off', screenshot: 'off', video: 'off' })

const mount = '/sousarcv3'
const channels = ['external', 'mcp']
const imageModes = tunnel ? [false, true] : [process.env.SOUSARC_TEST_CIMD_IMAGES === '1']
for (const publicPath of [undefined, mount]) {
  test.describe(publicPath ?? '直下', () => {
    test.use({ publicPath })
    test.describe('OAuth のブラウザー表示', () => {
      test.use({
        javaScriptEnabled: false, viewport: { width: 320, height: 700 },
        colorScheme: publicPath ? 'dark' : 'light',
      })
      test('中継後もスタイル、再開先、問い合わせ ID と JSON の互換性を保つ', async ({ page, request }, info) => {
        const service = await startHarness(info.project.name as Parameters<typeof startHarness>[0], {
          emailDelivery: false, publicPath,
        })
        try {
          await checkBrowserPages(page, request, service.base, publicPath ?? '')
        } finally {
          await service.close()
        }
      })
    })
    test('OAuth の交換と更新で別配置を拒否し、未知のトークンへの失効要求を受け付ける', async ({ request }, info) => {
      const service = await startHarness(info.project.name as Parameters<typeof startHarness>[0], {
        emailDelivery: false, publicPath,
      })
      try {
        await checkTokenRoutes(request, service.base, publicPath ? service.url : service.url + mount)
      } finally {
        await service.close()
      }
    })

    test.describe('公開CIMD', () => {
      test.skip(!process.env.SOUSARC_TEST_CIMD_URL && !tunnel, '公開 CIMD の URL または一時トンネルを指定した場合に実行')
      if (tunnel) testRejectedConsent()
      for (const channel of channels) {
        for (const withImages of imageModes) testAuthorization(channel, withImages)
      }
    })
  })
}

// No session is established, so none of these requests needs a public client document.
async function checkBrowserPages(page: Page, request: APIRequestContext, base: string, mount: string) {
  const endpoint = base + '/oauth/authorize'
  const forged = 'a'.repeat(32)
  await page.setExtraHTTPHeaders({ 'X-Request-ID': forged })
  async function visit(suffix: string, status: number) {
    const response = await page.goto(endpoint + suffix)
    expect(response?.status()).toBe(status)
    const headers = await response!.allHeaders()
    expect(headers['content-type']).toBe('text/html; charset=utf-8')
    expect(headers['cache-control']).toContain('no-store')
    expect(headers['referrer-policy']).toBe('no-referrer')
    const style = await page.locator('style').textContent()
    const digest = createHash('sha256').update(style!).digest('base64')
    expect(headers['content-security-policy']).toContain("style-src 'sha256-" + digest + "'")
    expect(headers['content-security-policy']).not.toContain('unsafe-inline')
    await expect(page.locator('.actions')).toHaveCSS('display', 'grid')
    await expect(page.getByRole('heading', { level: 1 })).toHaveCount(1)
    await expect(page.locator('script')).toHaveCount(0)
    return headers
  }
  async function fitsScreen() {
    expect(await page.locator('html').evaluate(el => el.scrollWidth <= el.clientWidth)).toBe(true)
  }
  const headers = await visit('', 400)
  expect(headers.vary).toContain('Accept')
  const id = headers['x-request-id']
  expect(id).toMatch(/^[a-f0-9]{32}$/)
  expect(id).not.toBe(forged)
  const details = page.locator('details')
  await expect(details.locator('dl')).toBeHidden()
  await page.keyboard.press('Tab')
  await expect(details.locator('summary')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(details.locator('dl')).toBeVisible()
  await expect(details).toContainText('request_incomplete')
  await expect(details).toContainText(id)
  await expect(page.getByRole('link')).toHaveAttribute('href', mount + '/')
  await fitsScreen()

  const params = {
    client_id: 'https://client.example.org/metadata.json', redirect_uri: 'https://client.example.org/return',
    response_type: 'code', resource: base + '/api/v1/mcp', scope: 'documents:read', state: 'private-state',
    code_challenge: 'A'.repeat(43), code_challenge_method: 'S256',
  }
  const query = '?' + new URLSearchParams(params)
  await visit(query, 200)
  const login = page.getByRole('link', { name: 'ログインする（新しいタブ）' })
  await expect(login).toHaveAttribute('target', '_blank')
  await expect(login).toHaveAttribute('rel', 'noopener noreferrer')
  const resume = mount + '/oauth/authorize' + query
  await expect(login).toHaveAttribute('href', mount + '/?' + new URLSearchParams({ oauth_return: resume }))
  await expect(page.getByRole('link', { name: 'ログイン済みのアカウントで続ける' })).toHaveAttribute('href', resume)
  await fitsScreen()

  const invalid = '?' + new URLSearchParams({ ...params, redirect_uri: 'http://client.example.org/return' })
  await visit(invalid, 400)
  await expect(details).toContainText('redirect_invalid')
  await expect(details).toContainText('invalid_client')
  expect(await page.content()).not.toMatch(/client\.example\.org|private-state|code_challenge/)
  const json = await request.get(endpoint + invalid, { headers: { Accept: 'application/json' }, maxRedirects: 0 })
  expect(json.status()).toBe(400)
  expect(json.headers().vary).toContain('Accept')
  expect(await json.json()).toEqual({ error: 'invalid_client' })

  const large = await request.post(endpoint, {
    headers: { Accept: 'text/html' }, data: Buffer.alloc(128 * 1024 + 1), maxRedirects: 0,
  })
  expect(large.status()).toBe(413)
  expect(large.headers()['content-type']).toBe('text/html; charset=utf-8')
  expect(await large.text()).toContain('request_invalid')
  expect(await large.text()).toContain(large.headers()['x-request-id'])
}

// Unknown credentials fail locally, before the server needs client metadata.
async function checkTokenRoutes(request: APIRequestContext, base: string, other: string) {
  const client_id = 'https://client.example.org/sousarc.json'
  const grants: Record<string, string>[] = [
    { grant_type: 'authorization_code', code: 'A'.repeat(43), code_verifier: 'B'.repeat(43) },
    { grant_type: 'refresh_token', refresh_token: 'unknown' },
  ]
  for (const channel of channels) {
    for (const grant of grants) {
      for (const [issuer, error] of [[other, 'invalid_target'], [base, 'invalid_grant']]) {
        const resource = issuer + '/api/v1/' + channel
        const response = await request.post(base + '/oauth/token', {
          form: { ...grant, client_id, resource }, maxRedirects: 0,
        })
        expect(response.status()).toBe(400)
        expect((await response.json()).error, grant.grant_type + ' ' + resource).toBe(error)
      }
    }
  }
  const revoke = await request.post(base + '/oauth/revoke', {
    form: { token: 'unknown', client_id }, maxRedirects: 0,
  })
  expect(revoke.status()).toBe(200)
}

function clientIdentifier() {
  const url = process.env.SOUSARC_TEST_CIMD_URL
  if (!url) throw Error('公開 CIMD の URL を取得できませんでした')
  return url
}

function testRejectedConsent() {
  test('登録していない戻り先と書き込み権限を拒否する', async ({ page, library }) => {
    const params = {
      client_id: clientIdentifier(), response_type: 'code', resource: library.base + '/api/v1/external',
      redirect_uri: 'http://127.0.0.1:12345/', scope: 'documents:read',
      code_challenge: randomBytes(32).toString('base64url'), code_challenge_method: 'S256',
    }
    for (const [override, error] of [
      [{ redirect_uri: params.redirect_uri + 'unregistered' }, 'invalid_client'],
      [{ scope: 'documents:write' }, 'invalid_scope'],
    ] as const) {
      const response = await page.request.get(library.base + '/oauth/authorize', {
        params: { ...params, ...override }, maxRedirects: 0,
      })
      expect(response.status()).toBe(400)
      expect(await response.json()).toMatchObject({ error })
    }
  })
}

function testAuthorization(channel: string, withImages: boolean) {
  const permissions = withImages ? '文書と画像' : '文書のみ'
  test(`${channel} への同意・コード交換・更新・所有者による失効を確認する（${permissions}）`, async ({ page, library, playwright, publicPath }) => {
    const clientId = clientIdentifier()
    const { base } = library
    const tokenEndpoint = base + '/oauth/token'
    if (!callbackPath.startsWith('/') || /[?#\\]/.test(callbackPath)) {
      throw Error('SOUSARC_TEST_CIMD_CALLBACK_PATH には / で始まるパスだけを指定してください')
    }
    const image = withImages ? await seedImageDocument(page, base) : undefined
    const state = randomBytes(32).toString('base64url')
    const verifier = randomBytes(32).toString('base64url')
    const listener = createServer()
    const client = await playwright.request.newContext({ baseURL: library.url, ignoreHTTPSErrors: true })
    try {
      listener.listen(0, '127.0.0.1')
      await once(listener, 'listening')
      const address = listener.address()
      if (!address || typeof address === 'string') throw Error('コールバックポートを取得できません')
      const redirect = `http://127.0.0.1:${address.port}${callbackPath}`
      const callback = new Promise<string>(resolve => listener.on('request', (req, res) => {
        const url = URL.parse(req.url ?? '/', redirect)
        const params = url?.searchParams
        const code = params?.get('code')
        if (req.method !== 'GET' || req.headers.referer || req.headers.host !== '127.0.0.1:' + address.port ||
            url?.pathname !== callbackPath || !code || params?.get('iss') !== base || params.get('state') !== state) {
          res.writeHead(400).end()
          return
        }
        res.writeHead(200, { 'Content-Type': 'text/plain', 'Cache-Control': 'no-store' }).end('SousARC')
        resolve(code)
      }))
      const resource = base + '/api/v1/' + channel
      const query = new URLSearchParams({ response_type: 'code', client_id: clientId, redirect_uri: redirect,
        code_challenge: createHash('sha256').update(verifier).digest('base64url'), code_challenge_method: 'S256',
        scope: image ? 'documents:read images:read' : 'documents:read', resource, state })
      const consent = await page.goto(base + '/oauth/authorize?' + query)
      expect(consent?.status(), '公開 CIMD の取得と認可要求の検証').toBe(200)
      await expect(page.locator('form')).toHaveAttribute('action', (publicPath ?? '') + '/oauth/authorize')
      await expect(page.getByText(/画像の読み取り（原本・縮小版）/)).toHaveCount(image ? 1 : 0)
      await page.getByLabel('対象の種類').selectOption('book')
      await page.getByLabel('対象の UUID').fill(book.key)
      await page.getByLabel('対象の UUID').press('Enter')
      await expect(page.getByRole('heading', { name: '外部連携の許可' })).toBeVisible()
      await page.getByRole('button', { name: 'この対象へのアクセスを許可' }).click()
      const code = await Promise.race([callback, delay(10_000, undefined, { ref: false })])
      if (!code) throw Error('戻り先・iss・state が一致する認可コードを受信できませんでした')
      const exchange = await client.post(tokenEndpoint, { form: { grant_type: 'authorization_code',
        code, code_verifier: verifier, client_id: clientId, redirect_uri: redirect, resource } })
      expect(exchange.status()).toBe(200)
      const pair = await exchange.json()
      expect(pair.scope).toBe(query.get('scope'))
      const headers = (token: string) => ({ Authorization: 'Bearer ' + token })
      const restHandle = (token: string) => client.post(base + '/api/v1/external/handles', { headers: headers(token), data: { key: book.key } })
      const mcp = (token: string, method: string, params: object = {}) => client.post(base + '/api/v1/mcp', {
        headers: { ...headers(token), Accept: 'application/json, text/event-stream' },
        data: { jsonrpc: '2.0', id: 1, method, params },
      })
      async function accessBook(token: string) {
        if (channel === 'mcp') {
          return mcp(token, 'tools/call', {
            name: 'resolve_document', arguments: { key: book.key, format: 'json' },
          })
        }
        const resolved = await restHandle(token)
        if (!resolved.ok()) return resolved
        return client.get(resource + '/documents/' + (await resolved.json()).handle + '/metadata', { headers: headers(token) })
      }
      const allowed = await accessBook(pair.access_token)
      expect(allowed.status()).toBe(200)
      const projection = await allowed.json()
      if (channel === 'mcp') {
        expect(projection.result?.structuredContent).toMatchObject({ key: book.key, handle: expect.any(String) })
        const tools = await mcp(pair.access_token, 'tools/list')
        expect(tools.status()).toBe(200)
        expect((await tools.json()).result.tools.map((tool: { name: string }) => tool.name).sort()).toEqual([
          ...(image ? ['asset_get'] : []),
          'get_document', 'get_handle', 'get_index', 'get_node', 'get_section',
          'list_document_relations', 'list_nodes', 'resolve_document', 'search',
        ])
        const searched = await mcp(pair.access_token, 'tools/call', { name: 'search', arguments: {
          query: book.title, fields: ['title'], methods: { exact: 1 }, preprocess: 'identity',
        } })
        expect(searched.status()).toBe(200)
        expect((await searched.json()).result?.structuredContent).toMatchObject({ hits: [{ entry: { key: book.key } }] })
        expect((await restHandle(pair.access_token)).status()).toBe(401)
      } else {
        expect(projection.entry.key).toBe(book.key)
        expect((await mcp(pair.access_token, 'ping')).status()).toBe(401)
      }

      // Confirm that refresh can narrow an image-enabled grant. The very
      // same document remains readable, but the old image URI must stop working.
      async function storedImage(token: string, key: string, bytes: Buffer) {
        if (channel === 'mcp') {
          const call = async (name: string, args: object) => {
            const reply = await mcp(token, 'tools/call', { name, arguments: args })
            expect(reply.status()).toBe(200)
            return (await reply.json()).result.structuredContent
          }
          const { handle } = await call('resolve_document', { key })
          const view = await call('get_document', { handle, format: 'annotated', images: 'links' })
          const uri = view.images[0].stored_uri
          expect(uri.startsWith('sousarc://documents/' + handle + '/revisions/')).toBe(true)
          const read = (bearer: string) => mcp(bearer, 'resources/read', { uri })
          const source = await read(token)
          expect(source.status()).toBe(200)
          const decoded = Buffer.from((await source.json()).result.contents[0].blob, 'base64')
          expect(decoded.equals(bytes)).toBe(true)
          return async (narrowed: string) => {
            const reply = await read(narrowed)
            expect(reply.status()).toBe(200)
            expect((await reply.json()).error.code).toBe(-32601)
          }
        }
        const resolved = await client.post(resource + '/handles', { headers: headers(token), data: { key } })
        expect(resolved.status()).toBe(200)
        const { handle } = await resolved.json()
        const reply = await client.get(resource + '/documents/' + handle + '/export?format=annotated&images=links', { headers: headers(token) })
        expect(reply.status()).toBe(200)
        const uri = (await reply.json()).images[0].stored_uri
        expect(uri.startsWith((publicPath ?? '') + '/api/v1/external/documents/' + handle + '/images/')).toBe(true)
        const read = (bearer: string) => client.get(uri, { headers: headers(bearer) })
        const source = await read(token)
        expect(source.status()).toBe(200)
        expect((await source.body()).equals(bytes)).toBe(true)
        return async (narrowed: string) => { expect((await read(narrowed)).status()).toBe(404) }
      }
      const checkRemoved = image && await storedImage(pair.access_token, image.saved.entry.key, image.bytes)
      const rotate = await client.post(tokenEndpoint, { form: {
        grant_type: 'refresh_token', refresh_token: pair.refresh_token, client_id: clientId, resource,
        ...(image && { scope: 'documents:read' }),
      } })
      expect(rotate.status()).toBe(200)
      const updated = await rotate.json()
      expect(updated.scope).toBe('documents:read')
      if (checkRemoved) await checkRemoved(updated.access_token)
      expect((await accessBook(pair.access_token)).status()).toBe(401)
      const renewed = await accessBook(updated.access_token)
      expect(renewed.status()).toBe(200)
      if (channel === 'mcp') expect((await renewed.json()).result?.structuredContent).toMatchObject({ key: book.key })
      const grantsPath = base + '/api/v1/auth/oauth-grants'
      const list = await page.request.get(grantsPath)
      expect(list.status()).toBe(200)
      const grants: { id: string; client_id: string; resource: string }[] = (await list.json()).grants
      const grant = grants.find(g => g.client_id === clientId)
      expect(grant?.resource).toBe(resource)
      const revoked = await page.request.delete(grantsPath + '/' + grant!.id, {
        headers: { Origin: library.url, 'X-SousARC-CSRF': '1' },
      })
      expect(revoked.status()).toBe(204)
      expect((await accessBook(updated.access_token)).status()).toBe(401)
      expect((await client.post(tokenEndpoint, { form: { grant_type: 'refresh_token', refresh_token: updated.refresh_token, client_id: clientId, resource } })).status()).toBe(400)
    } finally {
      listener.close()
      listener.closeAllConnections()
      await client.dispose()
    }
  })
}
