import { expect } from '@playwright/test'
import { createHash, randomBytes } from 'node:crypto'
import { once } from 'node:events'
import { createServer } from 'node:http'
import { book, test } from './editor-library.ts'

const clientId = process.env.SOUSARC_TEST_CIMD_URL
test.skip(!clientId, '公開HTTPSのCIMDにHTTPループバックの戻り先を登録した場合に実行')
test.use({ trace: 'off', screenshot: 'off', video: 'off' })

for (const channel of ['external', 'mcp'] as const) {
  test(`公開CIMDで ${channel} への同意・コード交換・更新・所有者による失効を確認する`, async ({ page, library, playwright }) => {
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
      const resource = library.url + '/api/v1/' + channel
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
      const restHandle = (token: string) => client.post('/api/v1/external/handles', { headers: headers(token), data: { key: book.key } })
      const mcp = (token: string, method: string, params: object = {}) => client.post('/api/v1/mcp', {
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

      const rotate = await client.post('/oauth/token', { form: { grant_type: 'refresh_token', refresh_token: pair.refresh_token, client_id: clientId!, resource } })
      expect(rotate.status()).toBe(200)
      const updated = await rotate.json()
      expect((await accessBook(pair.access_token)).status()).toBe(401)
      const renewed = await accessBook(updated.access_token)
      expect(renewed.status()).toBe(200)
      if (channel === 'mcp') expect((await renewed.json()).result?.structuredContent).toMatchObject({ key: book.key })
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
      expect((await accessBook(updated.access_token)).status()).toBe(401)
      expect((await client.post('/oauth/token', { form: { grant_type: 'refresh_token', refresh_token: updated.refresh_token, client_id: clientId!, resource } })).status()).toBe(400)
    } finally {
      await client.dispose()
      listener.closeAllConnections()
      listener.close()
    }
  })
}
