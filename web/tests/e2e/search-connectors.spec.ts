import { expect } from '@playwright/test'
import { book, money, read, test } from './editor-library.ts'

test('Book検索のAPI・MCP委任・閲覧版が同じ結果を返す', async ({ page, library, playwright }) => {
  const api = library.url + '/api/v1'
  const request = page.request
  const browserHeaders = { Origin: library.url, 'X-SousARC-CSRF': '1' }
  const { entry } = await read(page, '/api/v1/document-header?key=' + book.key, 'documentHeader')
  const input = { query: '交換札 受け取る', book: book.key, explain: true }
  const search = await request.post(api + '/search', { headers: browserHeaders, data: input })
  expect(search.status()).toBe(200)
  const ranking = await search.json()
  expect(ranking.hits).toEqual(expect.arrayContaining([expect.objectContaining({
    entry: expect.objectContaining({key: money.key}), anchor: money.anchor,
  })]))
  const snapshotPath = api + '/search/books/' + book.key + '/snapshot'
  const snapshot = await (await request.get(snapshotPath)).json()
  expect(snapshot.documents.some((d: {entry:{key:string}}) => d.entry.key === money.key)).toBe(true)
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
    const result = await rpc(input)
    expect(result.status()).toBe(200)
    expect((await result.json()).result.structuredContent).toEqual(ranking)
    expect((await external.get(snapshotPath)).status()).toBe(401)
    const editedScope = await rpc({...input, book: entry.workshop})
    const denied = await editedScope.json()
    expect(denied.error || denied.result?.isError).toBeTruthy()

    const logout = await request.post(api + '/auth/logout', {headers:browserHeaders, data:{}})
    expect(logout.ok()).toBe(true)
    expect((await rpc(input)).status()).toBe(401)
    expect((await request.get(snapshotPath)).status()).toBe(401)
  } finally {
    await external.dispose()
  }
})
