import { expect, test } from '@playwright/test'
import { once } from 'node:events'
import { readFile } from 'node:fs/promises'
import https from 'node:https'
import { dirname, join } from 'node:path'
import { account, button, chooseAccountAction, heading, userMenuButton } from './auth-helpers.ts'
import { article, book, money, owner, register } from './editor-library.ts'
import { startHarness } from './harness.ts'

type Harness = Awaited<ReturnType<typeof startHarness>>
const mount = '/apps/Arc-1.2_~/sousarcv3'
const mcp = '/api/v1/mcp'
const issuer = '/.well-known/oauth-authorization-server' + mount
const resource = '/.well-known/oauth-protected-resource' + mount
const discovery = [issuer, resource + mcp, resource + '/api/v1/external']
const mounted = (path: string) => path === mount || path.startsWith(mount + '/')

async function attachProxy(proxy: https.Server, { contentUrl, publicCa }: Harness) {
  const ca = await readFile(publicCa)
  proxy.setSecureContext({
    cert: await readFile(join(dirname(publicCa), 'web.pem')),
    key: await readFile(join(dirname(publicCa), 'web.key')),
  })
  const otherSite: string[] = []
  proxy.on('request', (req, res) => {
    const path = (req.url ?? '/').split('?')[0]
    if (!mounted(path) && !discovery.includes(path)) {
      otherSite.push(path)
      res.end('other site')
      return
    }
    // Keep the raw request target and public Host. Only the TLS destination changes.
    const upstream = https.request(contentUrl, {
      ca, family: 4, path: req.url, method: req.method, headers: req.headers,
    }, reply => {
      res.writeHead(reply.statusCode ?? 502, reply.headers)
      reply.pipe(res)
    })
    upstream.on('error', () => res.destroy())
    req.pipe(upstream)
  })
  return otherSite
}

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

test('別ポートの HTTPS 前段で同居サイトと検出経路を分け、公開 Host と Origin を維持する', async ({ page, request }, info) => {
  const proxy = https.createServer()
  let service: Harness | undefined
  try {
    proxy.listen(0, '127.0.0.1')
    await once(proxy, 'listening')
    const address = proxy.address()
    if (!address || typeof address === 'string') throw Error('HTTPS proxy port unavailable')
    service = await startHarness(info.project.name as Parameters<typeof startHarness>[0], {
      publicPort: address.port, publicPath: mount, emailDelivery: false,
    })
    const { url, base, contentUrl } = service
    expect(url).not.toBe(contentUrl)
    const otherSite = await attachProxy(proxy, service)
    const outside = ['/', '/apps/', '/apps/Arc-1.2_~/', '/api/v1/auth/me', '/assets/app.js', '/oauth/authorize', mount + '0/',
      '/.well-known/oauth-protected-resource', ...discovery.map(path => path + '/')]
    for (const path of outside) expect(await (await request.get(url + path)).text()).toBe('other site')
    const challenge = await request.post(base + mcp, { data: {}, maxRedirects: 0 })
    expect(challenge.status()).toBe(401)
    expect(challenge.headers()['www-authenticate']).toContain('resource_metadata="' + url + resource + mcp + '"')
    for (const path of discovery) {
      const metadata = await request.get(url + path, { maxRedirects: 0 })
      expect(metadata.status()).toBe(200)
      expect(await metadata.json()).toMatchObject(path === issuer
        ? { issuer: base, authorization_endpoint: base + '/oauth/authorize' }
        : { resource: base + path.slice(resource.length), authorization_servers: [base] })
    }
    const query = '?read=a%2Fb%2Fc%2Fd&tag=a+b%2Bc'
    const redirect = await request.get(base + query, { maxRedirects: 0 })
    expect(redirect.status()).toBe(308)
    expect(redirect.headers().location).toBe(mount + '/' + query)

    // Record only paths, never credentials or query strings.
    const leaks: string[] = []
    await page.context().route(target => /^https?:$/.test(target.protocol) && target.origin !== url, route => route.abort())
    page.context().on('request', req => {
      const { origin, pathname, protocol } = new URL(req.url())
      if (/^https?:$/.test(protocol) && (origin !== url || !mounted(pathname) || mounted(pathname.slice(mount.length))))
        leaks.push(pathname)
    })
    await register(page, base, owner)
    await chooseAccountAction(page, 'ログアウト')
    await expect(heading(page, 'ログイン')).toBeVisible()
    await service.seed(owner)
    const form = account(page)
    await form.getByLabel('利用者 ID').fill(owner)
    await form.getByRole('radio', { name: 'パスキー', exact: true }).check()
    await button(form, 'ログイン').click()
    await expect(userMenuButton(page)).toHaveAccessibleName(owner)
    await expect(article(page, book.title)).toBeVisible()
    const headers = { Origin: url, 'X-SousARC-CSRF': '1' }
    const search = await page.request.fetch(base + '/api/v1/search', {
      method: 'QUERY', headers, data: { book: book.key, query: 'sprites-money', fields: ['id'], methods: { exact: 1 } },
    })
    expect(search.status()).toBe(200)
    expect((await search.json()).hits[0].entry.key).toBe(money.key)

    // Legacy MCP checks the public Host on the authority, one hop beyond Content.
    const grant = await page.request.post(base + '/api/v1/search/delegations', { headers, data: { book: book.key } })
    expect(grant.ok()).toBe(true)
    const { token } = await grant.json()
    const ping = (host: string, origin: string, scheme = 'Bearer ') => request.post(host + mount + mcp, {
      headers: { Authorization: scheme + token, Origin: origin },
      data: { jsonrpc: '2.0', id: 1, method: 'ping' }, maxRedirects: 0,
    })
    const success = await ping(url, url)
    expect(success.status()).toBe(200)
    expect(await success.json()).toMatchObject({ id: 1, result: {} })
    expect((await ping(url, url, 'bEaReR  ')).status()).toBe(200)
    expect((await ping(contentUrl, url)).status()).toBe(403)
    expect((await ping(url, contentUrl)).status()).toBe(403)
    await page.close()
    expect(leaks).toEqual([])
    expect(otherSite).toEqual(outside)
  } finally {
    proxy.close()
    proxy.closeAllConnections()
    await service?.close()
  }
})
