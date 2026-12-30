import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chromium, expect } from '@playwright/test'
import { createServer } from 'vite'
import type { EditableBody } from '../src/reader/types.ts'
import type { ReferenceNode, ReferenceStep } from '../src/references/types.ts'

const source = '01900123-4567-7000-8000-000000000002'
const root = 'AAAAAAAAAAA'
const target = 'AAAAAAAAAAE'
const local: ReferenceNode = { type: 'block_reference', key: 'QgAAAAAAAAQ', ref: { kind: 'index', open: 0 } }
const snippet: ReferenceNode = { type: 'block_reference', key: 'QgAAAAAAAAg', ref: { kind: 'snippet', document: source } }
const other: ReferenceNode = { type: 'block_reference', key: 'QgAAAAAAAAM', ref: { kind: 'index', document: source } }
const body: EditableBody = {
  schema_version: 11,
  'doc-root': { type: 'section', anchor: root, heading: { level: 1, title: '本文' }, children: [
    local, snippet,
    { type: 'collapse', key: 'QgAAAAAAAAs', default_close: true, title: '詳細', children: [
      { type: 'section', anchor: target, heading: { level: 2, title: '同名' }, children: [other] },
    ] },
  ] },
}
const headings = [
  { level: 1, depth: 0, title: '同名', anchor: root },
  { level: 2, depth: 1, title: '同名', anchor: target },
] as const
const results: ReferenceStep['results'] = {
  [local.key]: { blocks: [], headings: [...headings] },
  [other.key]: { blocks: [], headings: [...headings] },
  [snippet.key]: { blocks: [
    { type: 'section', anchor: target, heading: { level: 2, title: '埋込' }, children: [] },
    { type: 'table', header: { metadata: { key: root }, settings: {} }, body: { rows: [] } },
    { type: 'paragraph', key: root, children: [
      { type: 'link', key: target, href: `sarcdoc:${source}#${target}`, children: [{ type: 'text', key: root, text: '出典' }] },
    ] },
  ] },
}

for (const schema_version of [11, 12]) test(`v${schema_version} shared reference rendering, lazy batches, archive isolation and snapshot invalidation`, {
  skip: existsSync(chromium.executablePath()) ? false : 'Playwright Chromium is not installed',
}, async t => {
  const server = await createServer({
    root: fileURLToPath(new URL('../', import.meta.url)), configFile: false, appType: 'custom', logLevel: 'silent',
    // This virtual entry runs for both schema versions alongside other reader fixtures.
    cacheDir: 'node_modules/.vite-reference-view',
    server: { host: '127.0.0.1', port: 0, ws: false },
    plugins: [{
      name: 'reference-view-fixture',
      resolveId(id) { return id === 'reference-view-fixture' ? '\0' + id : undefined },
      load(id) {
        if (id !== '\0reference-view-fixture') return
        return `
            import { createElement as h } from 'react'
            import { createRoot } from 'react-dom/client'
            import { DocumentContent } from '/src/reader/DocumentContent.tsx'
            import { reportSource } from '/src/references/observations.ts'
            import { ReferenceProvider, ReferenceView } from '/src/references/ReferenceView.tsx'
            const body = ${JSON.stringify({ ...body, schema_version })}
            const root = createRoot(document.querySelector('main'))
            const jobs = []
            window.Worker = class {
              postMessage({ id, refs, outline }) {
                const reply = this.onmessage
                jobs.push({ keys: refs.map(r => r.key).sort(), reply: data => reply({ data: {
                  id, versions: outline ? {} : { '${source}': 'v1' },
                  dependencies: Object.fromEntries(refs.map(r => [r.key, r.ref.document ? [r.ref.document] : []])),
                  ...data,
                } }) })
                document.body.dataset.jobs = JSON.stringify(jobs.map(job => job.keys))
              }
              terminate() {}
            }
            window.reportSource = reportSource
            window.reply = (key, attempt, data) => jobs.filter(job => job.keys.includes(key))[attempt].reply(data)
            const onDocumentLink = (...args) => { document.body.dataset.link = JSON.stringify(args) }
            window.mount = (archivePreview, refresh) => root.render(h(DocumentContent, { body, tabId: 4, onDocumentLink, archivePreview, refresh }))
            window.preview = () => root.render(h(ReferenceProvider, { body, onDocumentLink },
              h('div', { hidden: true }, h(ReferenceView, { node: ${JSON.stringify({ ...other, key: 'temporary' })}, preview: true,
                onStatus: status => { document.body.dataset.status = status } }))))
            window.mount(true, 0)
        `
      },
      configureServer(vite) {
        vite.middlewares.use((request, response, next) => {
          if (request.url !== '/') return next()
          response.setHeader('Content-Type', 'text/html; charset=utf-8')
          response.end('<!doctype html><main></main><script type="module" src="/@id/reference-view-fixture"></script>')
        })
      },
    }],
  })
  t.after(() => server.close())
  await server.listen()
  const browser = await chromium.launch({ executablePath: chromium.executablePath() })
  t.after(() => browser.close())
  const page = await browser.newPage()
  let pageErrors = 0
  page.on('pageerror', () => { pageErrors++ })
  t.after(() => assert.equal(pageErrors, 0))
  await page.goto(server.resolvedUrls!.local[0])
  const report = page.locator('body')
  const reply = async (key: string, attempt: number, data: unknown) => {
    await expect.poll(async () => {
      const jobs: string[][] = JSON.parse(await report.getAttribute('data-jobs') ?? '[]')
      return jobs.filter(keys => keys.includes(key)).length
    }).toBeGreaterThan(attempt)
    await page.evaluate(({ key, attempt, data }) => {
      (window as unknown as { reply: (key: string, attempt: number, data: unknown) => void }).reply(key, attempt, data)
    }, { key, attempt, data })
  }
  await expect(page.getByText('［スニペット］')).toBeVisible()
  await expect(page.locator('.reference-view')).toHaveCount(0)
  assert.equal(await report.getAttribute('data-jobs'), null)
  await page.evaluate('window.mount(false, 0)')
  await reply(local.key, 0, { results })
  await reply(snippet.key, 0, { results })
  assert.deepEqual(JSON.parse((await report.getAttribute('data-jobs'))!).sort(), [[local.key], [snippet.key]].sort())
  await expect(page.locator('.reference-view [data-anchor]')).toHaveCount(0)
  await expect(page.locator(`[data-anchor="${target}"]`)).toHaveCount(1)
  await expect(page.getByText('出典')).toHaveCount(1)
  await page.getByText('出典').click()
  await expect(report).toHaveAttribute('data-link', JSON.stringify([source, target, { returnTo: snippet.key }]))
  const index = page.locator(`[data-anchor="${local.key}"]`)
  await expect(index.locator('details')).not.toHaveAttribute('open')
  await index.locator('summary').click()
  await expect(index.getByRole('button', { name: '同名', exact: true })).toHaveCount(1)
  await index.getByRole('button', { name: /下位/ }).click()
  await index.getByRole('button', { name: '同名', exact: true }).last().click()
  await expect(page.locator('.reader-collapse')).toHaveAttribute('open')
  await reply(other.key, 0, { results })
  await page.locator(`[data-anchor="${other.key}"]`).getByRole('button', { name: '同名', exact: true }).last().click()
  await expect(report).toHaveAttribute('data-link', JSON.stringify([source, target, { returnTo: other.key }]))
  await page.evaluate(`window.reportSource('${source}', 'v2')`)
  await expect(page.getByText('参照先を利用できません')).toHaveCount(2)
  await expect(page.getByText('出典')).toHaveCount(0)
  await expect(index.locator('details')).toHaveAttribute('open')
  await page.getByRole('button', { name: '再取得' }).first().click()
  await expect(page.getByText('出典')).toHaveCount(0)
  await reply(local.key, 1, { results })
  await reply(other.key, 0, { results })
  await reply(snippet.key, 1, { status: 409 })
  await expect(index.locator('summary')).toBeVisible()
  await expect(page.getByText('参照先を利用できません').first()).toBeVisible()
  await expect(page.getByText('出典')).toHaveCount(0)
  await page.evaluate('window.preview()')
  await expect(report).toHaveAttribute('data-jobs', /temporary/)
  // The dependency was discovered inside another document, after the
  // worker started. A successful but late final check cannot restore it.
  const nested = '01900123-4567-7000-8000-000000000003'
  await page.evaluate(`window.reportSource('${nested}')`)
  await reply('temporary', 0, { versions: { [source]: 'v1', [nested]: 'v2' }, dependencies: { temporary: [source, nested] },
    results: { temporary: results[other.key] } })
  await expect(report).toHaveAttribute('data-status', 'error')
  await expect(page.locator('.reference-view')).toContainText('参照先を利用できません')
  await page.evaluate('window.mount(true, 0)')
  await expect(page.locator('.reference-view')).toHaveCount(0)
  await page.evaluate('window.preview()')
  await expect(report).toHaveAttribute('data-jobs', /temporary.*temporary/)
  await reply('temporary', 1, { results: { temporary: results[other.key] } })
  await expect(report).toHaveAttribute('data-status', 'ready')
  await page.evaluate(() => { window.dispatchEvent(new Event('sousarc-session-expired')) })
  await expect(report).toHaveAttribute('data-status', 'error')
  await expect(page.locator('.reference-view')).toHaveCount(0)
})
