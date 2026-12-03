import { expect } from '@playwright/test'
import { book, money, read, test } from './editor-library.ts'

test('Book検索のAPI・MCP委任・閲覧版が同じ結果を返す', async ({ page, library, playwright }) => {
  const api = library.url + '/api/v1'
  const request = page.request
  const browserHeaders = { Origin: library.url, 'X-SousARC-CSRF': '1' }
  const { entry } = await read(page, '/api/v1/document-header?key=' + book.key, 'documentHeader')
  const input = {
    query: '交換札 受け取る',
    book: book.key,
    context: {anchor_page: money.key, active_documents: [book.key], weights: {parent: 10, child: 5, tag: 3, link: 1}},
    explain: true,
  }
  const search = await request.post(api + '/search', { headers: browserHeaders, data: input })
  expect(search.status()).toBe(200)
  const ranking = await search.json()
  expect(ranking.hits).toEqual(expect.arrayContaining([expect.objectContaining({
    entry: expect.objectContaining({key: money.key}), anchor: money.anchor,
  })]))
  const snapshotPath = api + '/search/books/' + book.key + '/snapshot'
  const snapshot = await (await request.get(snapshotPath)).json()
  const moneyDoc = snapshot.documents.find((d: {entry: {key: string}}) => d.entry.key === money.key)
  expect(moneyDoc.entry.parent).toBeTruthy()
  const moneyHit = ranking.hits.find((hit: {entry: {key: string}}) => hit.entry.key === money.key)
  expect(moneyHit.proximity.anchor_distance).toBe(0)
  expect(moneyHit.proximity.anchor_strength).toBe(1)
  const fromParent = await request.post(api + '/search', {headers: browserHeaders, data: {
    ...input, fields: ['id'], methods: {exact: 1}, query: 'sprites-money',
    context: {anchor_page: moneyDoc.entry.parent, weights: {child: 5, tag: 0, link: 0}},
  }})
  expect(fromParent.ok()).toBe(true)
  const childHit = (await fromParent.json()).hits[0]
  expect(childHit.entry.key).toBe(money.key)
  expect(childHit.proximity.anchor_distance).toBe(1)
  expect(childHit.proximity.anchor_strength).toBeCloseTo(0.4)
  expect(childHit.proximity.bonus).toBeGreaterThan(0)
  expect((await (await request.get(snapshotPath)).json()).revision).toBe(snapshot.revision)
  const caps = await (await request.get(api + '/search/capabilities?book=' + book.key)).json()
  expect(caps.methods).toContain('regex')
  const globalCaps = await (await request.get(api + '/search/capabilities')).json()
  expect(globalCaps.methods).not.toContain('regex')
  const refused = await request.post(api + '/search', { headers: browserHeaders, data: { query: '交換', methods: {regex:1} } })
  expect(refused.ok()).toBe(false)
  const grant = await request.post(api + '/search/delegations', { headers: browserHeaders, data: { book: book.key } })
  expect(grant.ok()).toBe(true)
  const { token } = await grant.json()
  const external = await playwright.request.newContext({ ignoreHTTPSErrors: true })
  const rpc = (args: object) => external.post(api + '/mcp', {
    headers: { Authorization: 'Bearer ' + token, Accept: 'application/json, text/event-stream' },
    data: {jsonrpc:'2.0',id:1,method:'tools/call',params:{name:'search',arguments:args}},
  })
  try {
    const delegatedInput = {query: input.query, context: input.context, explain: input.explain}
    const result = await rpc(delegatedInput)
    expect(result.status()).toBe(200)
    expect((await result.json()).result.structuredContent).toEqual(ranking)
    expect((await external.get(snapshotPath)).status()).toBe(401)
    const editedScope = await rpc({...input, book: entry.workshop})
    const denied = await editedScope.json()
    expect(denied.error || denied.result?.isError).toBeTruthy()

    const logout = await request.post(api + '/auth/logout', {headers:browserHeaders, data:{}})
    expect(logout.ok()).toBe(true)
    expect((await rpc(delegatedInput)).status()).toBe(401)
    expect((await request.get(snapshotPath)).status()).toBe(401)
  } finally {
    await external.dispose()
  }
})
