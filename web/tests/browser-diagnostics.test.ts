import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { test } from 'node:test'
import { chromium } from '@playwright/test'
import { createServer } from 'vite'

test('browser diagnostics contain only fixed codes while tree notices and recovery stay functional', {
  skip: !existsSync(chromium.executablePath()) ? 'Chromium is not installed'
    : !existsSync(new URL('../src/generated/sousarc_ssdf_bg.wasm', import.meta.url)) ? 'Requires build:wasm' : false,
}, async t => {
  const server = await createServer({
    configFile: false, appType: 'custom', logLevel: 'silent', cacheDir: 'node_modules/.vite-diagnostics',
    server: { host: '127.0.0.1', port: 0, hmr: false },
    define: { 'process.env.NODE_ENV': '"production"' },
    plugins: [{
      name: 'diagnostic-fixture',
      resolveId(id) { return id === 'diagnostic-fixture' ? '\0' + id : undefined },
      load(id) {
        if (id !== '\0diagnostic-fixture') return undefined
        return `
          import { rootDiagnostics } from '/src/browserDiagnostics.ts'
          import { createElement } from 'react'
          import { createRoot } from 'react-dom/client'
          export function fail(error) {
            createRoot(document.querySelector('main'), rootDiagnostics).render(createElement(() => { throw error }))
            setTimeout(() => { throw error }, 0)
            void Promise.reject(error)
          }
        `
      },
    }],
  })
  t.after(() => server.close())
  await server.listen()
  const browser = await chromium.launch({ executablePath: chromium.executablePath() })
  t.after(() => browser.close())
  const page = await browser.newPage()
  const codes: string[] = []
  let exceptions = 0
  page.on('pageerror', () => { exceptions++ })
  page.on('console', message => {
    if (!message.args().length) return
    const code = message.text()
    if (message.type() === 'info' && code.includes('React DevTools')) return
    codes.push(message.args().length === 1 && [
      'tree.move.denied', 'tree.move.unknown', 'tree.refresh.failure',
      'web.promise.failure', 'web.runtime.failure', 'web.render.failure',
    ].includes(code) ? code : 'unexpected')
  })
  const origin = server.resolvedUrls!.local[0]
  await page.route(origin, route => route.fulfill({ contentType: 'text/html', body: '<main></main>' }))
  await page.route('**/*.wasm*', async route => {
    const response = await route.fetch()
    await route.fulfill({ response, contentType: 'application/octet-stream' })
  })
  await page.goto(origin)
  const complete = page.waitForEvent('console', { predicate: () => codes.length >= 7, timeout: 5000 })
  const result = await page.evaluate(async () => {
    const diagnostics = '/@id/diagnostic-fixture'
    const moves = '/src/reader/treeMove.ts'
    const { fail } = await import(diagnostics)
    const { applyTreeMove } = await import(moves)
    const workshop = '01900123-4567-7000-8000-000000000001'
    const source = '01900123-4567-7000-8000-000000000002'
    const input = { source_key: source, source_parent_key: workshop, destination_parent_key: workshop,
      anchor_key: null, placement: 'last', source_revision: '0', destination_revision: '0' }
    const secret = 'private-reason\n\u001b[31m' + 'a'.repeat(20000)
    const lost = new Error(secret, { cause: new Error('private-cause') })
    const refreshError = new Error('private-refresh')
    const notices: boolean[] = []
    window.addEventListener('sousarc-tree-move-notice', event => {
      const detail = event.detail
      notices.push(detail.workshop === workshop && detail.source_key === source &&
        detail.type === 'id-conflict' && detail.conflicts[0].id === 'private-id')
    })
    let writes = 0
    let refreshes = 0
    const original = window.fetch
    const results = []
    for (const scenario of ['conflict', 'rejected', 'lost', 'refresh']) {
      window.fetch = async (path, options) => {
        if (options?.method !== 'POST') return original(path, options)
        writes++
        if (scenario === 'lost') throw lost
        if (scenario === 'rejected') return new Response(secret, { status: 404 })
        // MessagePack for the conflict and the successful receipt.
        const bytes = scenario === 'conflict' ? '\x81\xa9conflicts\x91\x81\xa2id\xaaprivate-id' : '\x81\xaesuspended_tags\x90'
        return new Response(Uint8Array.from(bytes, c => c.charCodeAt(0)), {
          status: scenario === 'conflict' ? 409 : 200, headers: { 'Content-Type': 'application/msgpack' },
        })
      }
      try {
        await applyTreeMove(workshop, input, async () => {
          refreshes++
          if (scenario === 'refresh' || scenario === 'lost') throw refreshError
        })
        results.push(false)
      } catch (error) {
        results.push(scenario === 'lost' ? error === lost : scenario === 'refresh' ? error === refreshError
          : (error as { status?: number }).status === (scenario === 'conflict' ? 409 : 404))
      }
    }
    window.fetch = original
    fail(lost)
    return { writes, refreshes, notices, results }
  })
  assert.deepEqual(result, { writes: 4, refreshes: 4, notices: [true], results: [true, true, true, true] })
  await complete
  assert.equal(exceptions, 0)
  assert.deepEqual(codes.slice(0, 4), ['tree.move.denied', 'tree.move.unknown', 'tree.refresh.failure', 'tree.refresh.failure'])
  assert.deepEqual(codes.slice(4).sort(), ['web.promise.failure', 'web.render.failure', 'web.runtime.failure'])
})
