import { expect, test, type APIRequestContext, type Page } from '@playwright/test'
import { execFile } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { promisify } from 'node:util'
import { account, button } from './auth-helpers.ts'
import { article, book, edit, header, money, owner, register } from './editor-library.ts'
import { startHarness } from './harness.ts'

type Harness = Awaited<ReturnType<typeof startHarness>>
const readQuery = '?read=' + encodeURIComponent(owner + '/sousarc/' + book.id + '/sprites-culture/sprites-money')
const mounts = ['/sousarcv3', '/apps/Arc-1.2_~/sousarcv3']
const api = '/api/v1'
const mcp = api + '/mcp'
const rest = api + '/external'

// The registration and CLI cases below use live, temporary credentials.
test.use({ trace: 'off', screenshot: 'off', video: 'off' })

for (const publicPath of [
  undefined, '', ...mounts, '/sousarcv3/', '/apps/Arc-1.2_~/',
  '/api/v1/external', '/assets/arc/assets', '/apps/.well-known/arc',
]) {
  test('同じ署名済み Web の入口と配信範囲 ' + (publicPath === '' ? '直下を明示' : publicPath ?? '省略'), async ({ page, request }, info) => {
    const service = await startHarness(info.project.name as Parameters<typeof startHarness>[0], {
      emailDelivery: false, publicPath,
    })
    try {
      const { url, base } = service
      const mount = base.slice(url.length)
      if (mount) {
        for (const method of ['GET', 'HEAD']) {
          const redirect = await request.fetch(base + readQuery, {
            method, maxRedirects: 0, headers: { 'X-Forwarded-Prefix': '/elsewhere' },
          })
          expect(redirect.status()).toBe(308)
          expect(redirect.headers().location).toBe(mount + '/' + readQuery)
        }
        expect([404, 405]).toContain((await request.post(base, { maxRedirects: 0 })).status())
        const parents = mount.split('/').slice(1, -1).map((_, i, parts) => '/' + parts.slice(0, i + 1).join('/') + '/')
        for (const outside of [...parents, '/', '/assets/missing.js', api + '/auth/me', '/oauth/authorize',
          mount + '0/', mount + mount + '/', mount + '/internal/', mount + '/.well-known/oauth-authorization-server',
          '/.well-known/oauth-authorization-server', '/.well-known/oauth-protected-resource']) {
          expect((await request.get(url + outside, { maxRedirects: 0 })).status(), outside).toBe(404)
        }
      }
      const response = await page.goto(base)
      expect(response?.status()).toBe(200)
      expect(Boolean(response?.request().redirectedFrom())).toBe(Boolean(mount))
      expect(response?.request().redirectedFrom()?.redirectedFrom() ?? null).toBeNull()
      await expect(page).toHaveURL(base + '/')
      await expect(button(account(page), 'ログイン')).toBeVisible()
      const paths = await page.locator('script[src],link[rel=stylesheet]').evaluateAll(elements =>
        elements.map(el => new URL(el.getAttribute('src') ?? el.getAttribute('href')!, document.URL).pathname))
      expect(paths.some(p => p.endsWith('.js'))).toBe(true)
      expect(paths.some(p => p.endsWith('.css'))).toBe(true)
      for (const file of paths) {
        expect(file.startsWith(mount + '/assets/')).toBe(true)
        expect((await request.get(url + file)).status()).toBe(200)
        if (mount) expect((await request.get(url + file.slice(mount.length))).status()).toBe(404)
      }
      expect((await request.get(base + '/assets/missing.js')).status()).toBe(404)
      expect((await request.get(base + api + '/auth/options')).status()).toBe(200)
      expect((await request.get(base + api + '/auth/me')).status()).toBe(401)
    } finally {
      await service.close()
    }
  })
}

async function discovery(request: APIRequestContext, { url, base }: Harness, path: string) {
  const metadata = url + '/.well-known/oauth-protected-resource' + path
  const issuer = url + '/.well-known/oauth-authorization-server' + path
  expect(await (await request.get(issuer)).json()).toMatchObject({
    issuer: base, authorization_endpoint: base + '/oauth/authorize',
    token_endpoint: base + '/oauth/token', revocation_endpoint: base + '/oauth/revoke',
  })
  for (const resource of [mcp, rest]) {
    const endpoint = base + resource + (resource === rest ? '/search' : '')
    const method = resource === rest ? 'QUERY' : 'POST'
    const response = await request.fetch(endpoint, { method, data: {} })
    expect(response.status()).toBe(401)
    const challenge = response.headers()['www-authenticate']
    expect(challenge).toMatch(/^Bearer\b/)
    expect(challenge).not.toContain('invalid_token')
    if (resource === mcp) expect(challenge).toContain('resource_metadata="' + metadata + resource + '"')
    else expect(challenge).not.toContain('resource_metadata')
    expect(await (await request.get(metadata + resource)).json()).toMatchObject({
      resource: base + resource, authorization_servers: [base],
    })
    const invalid = await request.fetch(endpoint, { method, data: {}, headers: { Authorization: 'Bearer wrong' } })
    expect(invalid.status()).toBe(401)
    expect(invalid.headers()['www-authenticate']).toContain('invalid_token')
    const other = await request.fetch(endpoint, { method, data: {}, headers: { Origin: 'https://other.example' } })
    expect(other.status()).toBe(403)
    expect(other.headers()['www-authenticate']).toBeUndefined()
  }
  const params = {
    client_id: 'https://client.example.org/sousarc.json', redirect_uri: 'https://client.example.org/callback',
    response_type: 'code', scope: 'documents:read', resource: base + mcp,
    code_challenge: 'A'.repeat(43), code_challenge_method: 'S256', state: 'mounted',
  }
  const consent = await request.get(base + '/oauth/authorize', { params })
  expect(consent.status()).toBe(200)
  expect(consent.headers()['content-security-policy']).toContain("default-src 'none'")
  expect(consent.headers()['cache-control']).toContain('no-store')
  const html = await consent.text()
  const resume = path + '/oauth/authorize?' + new URLSearchParams(params)
  expect(html).toContain(path + '/?' + new URLSearchParams({ oauth_return: resume }))
  expect(html).toContain(resume.replaceAll('&', '&amp;'))
  const wrongResource = await request.get(base + '/oauth/authorize', { params: { ...params, resource: url + mcp } })
  expect(wrongResource.status()).toBe(400)
  const options = await request.fetch(base + rest + '/search', { method: 'OPTIONS' })
  expect(options.status()).toBe(204)
  expect(options.headers().allow).toBe('QUERY, OPTIONS')
}

async function checkPublicApi(page: Page, request: APIRequestContext, service: Harness) {
  const { url, base } = service
  const issue = await page.request.post(base + api + '/auth/api-tokens', {
    headers: { Origin: url, 'X-SousARC-CSRF': '1' },
    data: { name: 'mounted', target: { kind: 'book', key: book.key }, read: true, write: true },
  })
  expect(issue.status()).toBe(201)
  const { token } = await issue.json()
  const resolve = (locator: string) => request.post(base + rest + '/handles', {
    headers: { Authorization: 'Bearer ' + token }, data: { url: locator },
  })
  const result = await resolve(base + '/' + readQuery)
  expect(result.status()).toBe(200)
  expect((await result.json()).key).toBe(money.key)
  for (const wrong of [url + '/', url + '/other/', base + '0/']) {
    expect([400, 404]).toContain((await resolve(wrong + readQuery)).status())
  }
  const { stdout } = await promisify(execFile)('cargo', [
    'xtask', 'verify-external-api', '--public-url', base + '/', '--ca-cert', service.publicCa,
    '--query', '受け取るもの',
  ], {
    cwd: fileURLToPath(new URL('../../../', import.meta.url)),
    env: { ...process.env, SOUSARC_EXTERNAL_API_TOKEN: token },
  })
  expect(stdout).toContain('Public external API verification passed')
  expect(stdout.includes(token)).toBe(false)
}

for (const path of mounts) {
  test('指定パスでの OAuth 検出と認可開始、REST と MCP のチャレンジ ' + path, async ({ request }, info) => {
    const service = await startHarness(info.project.name as Parameters<typeof startHarness>[0], {
      emailDelivery: false, publicPath: path,
    })
    try {
      await discovery(request, service, path)
    } finally {
      await service.close()
    }
  })

  test('指定パスでの登録・共有・検索・編集と外部 API ' + path, async ({ page, request }, info) => {
    const service = await startHarness(info.project.name as Parameters<typeof startHarness>[0], {
      emailDelivery: false, publicPath: path,
    })
    try {
      const { url, base } = service
      // Record paths only. Never log the query, fragment or headers.
      const paths = new Set<string>()
      const assets = new Map<string, number>()
      const violations: string[] = []
      page.context().on('request', request => {
        const target = new URL(request.url())
        if (target.origin === url) paths.add(target.pathname)
      })
      page.context().on('response', response => {
        const target = new URL(response.url())
        if (target.origin === url && target.pathname.startsWith(path + '/assets/'))
          assets.set(target.pathname, response.status())
      })
      page.on('console', message => {
        if (/content security policy/i.test(message.text())) violations.push(message.type())
      })
      await register(page, base + '/', owner)
      await service.seed(owner)
      await page.goto(base + readQuery + '#' + money.anchor)
      await expect(page).toHaveURL(base + '/' + readQuery + '#' + money.anchor)
      await expect(article(page, money.title).getByRole('heading', { name: '交換札の仕組み' })).toBeInViewport()
      await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: url })
      await button(header(page), 'アドレスをコピー').click()
      await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe(base + '/' + readQuery)
      // Book 検索は IPADIC を Worker で使い、大きな NEologd は権威側で処理する。
      const searchPath = path + api + '/search'
      const capabilities = await page.request.get(url + searchPath + '/capabilities?book=' + book.key)
      expect(capabilities.ok()).toBe(true)
      const dictionary = (await capabilities.json()).dictionary?.name
      if (process.env.SOUSARC_TEST_SEARCH_DICTIONARY) expect(['ipadic', 'ipadic-neologd']).toContain(dictionary)
      const serverSearch = dictionary === 'ipadic-neologd'
      const localDictionary = dictionary === 'ipadic' && !!process.env.SOUSARC_TEST_CONTENT_DICTIONARY
      await page.getByRole('button', { name: /^詳細検索/ }).click()
      const settings = page.getByRole('dialog', { name: '詳細検索' })
      await settings.getByRole('radio', { name: /現在のBook/ }).check()
      await settings.getByLabel('検索語', { exact: true }).fill('交換札')
      if (localDictionary || serverSearch) {
        await settings.getByLabel('前処理').selectOption('lindera')
        await expect(settings).toContainText('辞書　' + dictionary)
      }
      await button(settings, '検索する').click()
      const results = page.getByRole('region', { name: '検索結果', exact: true })
      await expect(results.locator('.reader-link strong').first()).toBeVisible({ timeout: 60_000 })
      expect(paths.has(searchPath + '/books/' + book.key + '/revision')).toBe(true)
      expect(paths.has(searchPath + '/books/' + book.key + '/snapshot')).toBe(!serverSearch)
      expect(paths.has(searchPath)).toBe(serverSearch)
      const assetsForSearch = [...paths].filter(p => p.startsWith(searchPath + '/dictionary/'))
      expect(assetsForSearch).toHaveLength(localDictionary ? 9 : 0)
      if (localDictionary) {
        const metadata = assetsForSearch.find(p => p.endsWith('/metadata.json'))
        expect(metadata).toBeDefined()
        const head = await page.request.head(url + metadata)
        expect(head.status()).toBe(200)
        expect(Number(head.headers()['content-length'])).toBeGreaterThan(0)
      }
      await page.goto(base + '/' + readQuery)
      await edit(page)
      await checkPublicApi(page, request, service)
      expect([...paths].filter(p => p !== path && (!p.startsWith(path + '/') || p.startsWith(path + path + '/')))).toEqual([])
      expect(paths.has(path + api + '/auth/me')).toBe(true)
      for (const extension of ['.css', '.js', '.wasm']) {
        expect([...assets].some(([name, status]) => name.endsWith(extension) && status === 200), extension).toBe(true)
      }
      expect([...assets].filter(([, status]) => status >= 400)).toEqual([])
      expect(violations).toEqual([])
    } finally {
      await service.close()
    }
  })
}
