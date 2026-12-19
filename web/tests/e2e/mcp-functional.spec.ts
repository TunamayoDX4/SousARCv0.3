import { expect } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import type { Hit, SaveReceipt } from '../../src/reader/types.ts'
import { book, life, money, owner } from './editor-library.ts'
import { json, test } from './browsing-client.ts'

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

type SearchResult = {
  hits: (Hit & { document_handle: string })[]
  node_hits: { document_key: string; document_handle: string; node_handle: string }[]
  incomplete: boolean
}
type ToolError = { result: { isError: boolean; content: { type: string; text: string }[] } }
type Resolved = { key: string; handle: string; revision: string }
const exact = { methods: { exact: 1 }, preprocess: 'identity' }
const moneyId = 'sprites-money'
const byId = { ...exact, query: moneyId, fields: ['id'] }
const byCell = { ...exact, query: '受け取るもの', fields: ['body'] }
const documentPath = (handle: string) => '/documents/' + encodeURIComponent(handle)

test('両対応版でMCPを初期化し、PATごとのツールとエラーを確認する', async ({ browse }) => {
  const ordinary = await browse.issue('mcp-wire')
  const sessions = await browse.issue('mcp-wire-sessions', { sessions: true })
  const baseTools = [
    'get_document', 'get_handle', 'get_index', 'get_node', 'get_section',
    'list_document_relations', 'list_nodes', 'resolve_document', 'search',
  ]
  for (const [version, pat, expected] of [
    ['2025-11-25', sessions, [...baseTools, 'manage_session', 'move_cursor'].sort()],
    ['2025-06-18', ordinary, baseTools],
  ] as const) {
    const initial = await pat.mcp({
      jsonrpc: '2.0', id: 'initialize', method: 'initialize',
      params: { protocolVersion: version, capabilities: {}, clientInfo: { name: 'sousarc-qa', version: '1' } },
    })
    expect(initial.mcpSessionId).toBeUndefined()
    expect(json(initial)).toMatchObject({
      jsonrpc: '2.0', id: 'initialize', result: { protocolVersion: version, capabilities: { tools: {} } },
    })
    const notification = await pat.mcp({ jsonrpc: '2.0', method: 'notifications/initialized' }, version)
    expect([notification.status, notification.text]).toEqual([202, ''])
    expect(json(await pat.mcp({ jsonrpc: '2.0', id: 1, method: 'ping' }, version))).toEqual({
      jsonrpc: '2.0', id: 1, result: {},
    })
    const listing = json<{ id: number; result: { tools: { name: string; inputSchema: { properties: object } }[] } }>(
      await pat.mcp({ jsonrpc: '2.0', id: 2, method: 'tools/list' }, version),
    )
    expect(listing.id).toBe(2)
    expect(listing.result.tools.map(tool => tool.name).sort()).toEqual(expected)
    const search = listing.result.tools.find(tool => tool.name === 'search')!
    expect(search.inputSchema.properties).toHaveProperty('condition')
    expect(Object.hasOwn(search.inputSchema.properties, 'session_code')).toBe(pat === sessions)
    expect(json(await pat.mcp({
      jsonrpc: '2.0', id: 'search', method: 'tools/call', params: { name: 'search', arguments: byId },
    }, version))).toMatchObject({
      id: 'search', result: { structuredContent: { hits: [{ entry: { key: money.key } }] } },
    })
  }

  const wrongVersion = await ordinary.mcp({ jsonrpc: '2.0', id: 1, method: 'ping' }, '2024-11-05')
  expect(json(wrongVersion, [400])).toMatchObject({ error: { code: -32600 } })
  const wrongArgs = await ordinary.rpc('resolve_document', { key: money.key, url: 'sarcdoc:' + money.key })
  expect(json(wrongArgs)).toMatchObject({ error: { code: -32602 } })
  const denied = json<ToolError>(await ordinary.rpc('manage_session', { action: 'create' })).result
  expect(denied.isError).toBe(true)
  expect(denied.content[0].text).toContain('HTTP 403')
  expect((await ordinary.revoke()).status).toBe(204)
  expect((await ordinary.mcp({ jsonrpc: '2.0', id: 2, method: 'tools/list' }, '2025-11-25')).status).toBe(401)
})

test('MCP検索の各方式・前処理・条件・順位を公開RESTと照合する', async ({ browse }) => {
  const pat = await browse.issue('mcp-search')
  const search = async (arguments_: object) => {
    const result = (await pat.tool<SearchResult>('search', arguments_)).structuredContent
    expect(result).toEqual(json(await pat.rest('QUERY', '/search', arguments_)))
    return result
  }
  for (const [method, term] of [
    ['exact', moneyId], ['prefix', 'sprites-mon'], ['partial', 'ites-money'],
    ['regex', '^sprites-money$'], ['distance', 'sprites-monez'], ['bm25', moneyId], ['vector', moneyId],
  ]) {
    await test.step(method, async () => {
      const output = await search({ condition: { term }, fields: ['id'], methods: { [method]: 1 }, explain: true })
      expect(output.hits[0]).toMatchObject({
        entry: { key: money.key }, field: 'id', evidence: expect.arrayContaining([expect.objectContaining({ method })]),
      })
      expect(output.node_hits).toEqual([])
      expect(output.incomplete).toBe(false)
    })
  }

  const def = await search({ query: moneyId, fields: ['id'] })
  expect(def.hits[0].entry.key).toBe(money.key)
  const weighted = await search({
    ...byId, methods: { exact: 0, prefix: 2, partial: 0.25 }, explain: true,
  })
  expect(weighted.hits[0]).toMatchObject({
    entry: { key: money.key }, evidence: expect.arrayContaining([expect.objectContaining({ method: 'prefix' })]),
  })
  for (const [preprocess, query, matches] of [
    ['raw', moneyId, true], ['raw', moneyId.toUpperCase(), false],
    ['identity', 'ＳＰＲＩＴＥＳ－ＭＯＮＥＹ', true], ['lines', moneyId, true], ['whitespace', moneyId, true],
  ] as const) {
    const { hits } = await search({ ...byId, preprocess, query })
    expect(hits.map(hit => hit.entry.key), preprocess).toEqual(matches ? [money.key] : [])
  }
  const partial = { methods: { partial: 1 }, preprocess: 'identity', fields: ['title'] }
  expect((await search({ ...partial, query: 'スプライト 通貨' })).hits.map(hit => hit.entry.key)).toEqual([money.key])
  const boolean = {
    and: [{ or: [{ term: '通貨' }, { term: '生態' }] }, { not: { term: '生態' } }],
  }
  expect((await search({ ...partial, condition: boolean })).hits.map(hit => hit.entry.key)).toEqual([money.key])
  for (const [field, query] of [
    ['title', money.title], ['heading', '交換札の仕組み'],
    ['overview', 'スプライトが取引に使う交換札の仕組みです。'], ['body', byCell.query],
  ]) {
    const output = await search({ ...exact, query, fields: [field] })
    expect(output.hits).toEqual(expect.arrayContaining([expect.objectContaining({ entry: expect.objectContaining({ key: money.key }), field })]))
  }
  for (const kind of ['book', 'page', 'tag'] as const) {
    const output = await search({ ...partial, query: 'スプライト', kinds: [kind] })
    expect(output.hits.length).toBeGreaterThan(0)
    expect(new Set(output.hits.map(hit => hit.entry.kind))).toEqual(new Set([kind]))
  }
  const ranking = { query: 'sprites-', fields: ['id'], kinds: ['page'], methods: { prefix: 1 }, limit: 1 }
  const tree = await search({ ...ranking, sort: 'tree' })
  expect(tree.hits.map(hit => hit.entry.key)).toEqual([life.key])
  expect(tree.incomplete).toBe(false)
  const nearby = await search({
    ...ranking, sort: 'relevance', explain: true,
    context: { anchor_page: money.key, active_documents: [life.key], weights: { parent: 10, child: 5, tag: 0, link: 0 } },
  })
  expect(nearby.hits).toMatchObject([{ entry: { key: money.key }, proximity: { anchor_distance: 0, anchor_strength: 1 } }])
  expect(await search({ ...partial, query: '存在しない検証用単語7456' })).toEqual({ hits: [], node_hits: [], incomplete: false })

  const lindera = { query: '修理する', preprocess: 'lindera', fields: ['body'], methods: { bm25: 1 }, explain: true }
  if (process.env.SOUSARC_TEST_SEARCH_DICTIONARY) {
    const morphological = await search(lindera)
    expect(morphological.hits.find(hit => hit.entry.id === 'sprites-technology')).toMatchObject({
      field: 'body', evidence: expect.arrayContaining([expect.objectContaining({ method: 'bm25' })]),
    })
  } else {
    const rejected = json<ToolError>(await pat.rpc('search', lindera)).result
    expect(rejected.isError).toBe(true)
    expect(rejected.content[0].text).toContain('HTTP 400')
  }
  for (const invalid of [
    { ...partial, condition: boolean, query: '通貨' },
    { ...byId, methods: { exact: 0 } },
    { ...byId, condition: { term: '[' }, query: '', methods: { regex: 1 } },
    { ...byId, limit: 201 },
  ]) {
    const rejected = json<ToolError>(await pat.rpc('search', invalid)).result
    expect(rejected.isError).toBe(true)
    expect(rejected.content[0].text).toContain('HTTP 400')
  }
})

test('検索の走査上限に達した場合は有効なヒットと不完全フラグを返す', async ({ browse }) => {
  const pat = await browse.issue('mcp-search-budget', { sessions: false, write: true })
  const parent = (await pat.tool<Resolved>('resolve_document', { key: book.key })).structuredContent
  const large = json<SaveReceipt>(await pat.rest('POST', '/pages', {
    parent_handle: parent.handle, request_id: randomUUID(), title: '検索上限の検証',
    body: {
      schema_version: 9,
      'doc-root': {
        type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '検索上限の検証' },
        children: [{ type: 'code_block', key: 'AAAAAAAAAAE', language: 'text', text: 'x'.repeat(66 * 1024) }],
      },
    },
  }))
  const result = await pat.tool<SearchResult>('search', byCell)
  expect(result.structuredContent).toEqual(json(await pat.rest('QUERY', '/search', byCell)))
  expect(result.structuredContent.incomplete).toBe(true)
  expect(result.structuredContent.hits.map(hit => hit.entry.key)).toContain(money.key)
  expect(result.structuredContent.hits.every(hit => hit.entry.key !== large.entry.key)).toBe(true)
  expect(result.content[0].text).toContain('incomplete results')
})

test('文書・節・表セルの識別子と出力形式を公開RESTと照合する', async ({ browse, library }) => {
  const pat = await browse.issue('mcp-read-formats')
  const byKey = (await pat.tool<Resolved>('resolve_document', { key: money.key, kind: 'page', book_key: book.key })).structuredContent
  const { handle, revision } = byKey
  const path = documentPath(handle)
  const readerUrl = library.url + '/?read=' + encodeURIComponent(`${owner}/sousarc/${book.id}/sprites-culture/${moneyId}`)
  for (const url of [readerUrl, 'sarcdoc:' + money.key]) {
    expect((await pat.tool<Resolved>('resolve_document', { url })).structuredContent).toMatchObject({ handle, key: money.key, revision })
  }
  const info = (await pat.tool('get_handle', { handle, include: ['description', 'snippet'] })).structuredContent
  expect(info).toMatchObject({
    handle, expires_at: expect.any(Number), document: { key: money.key, title: money.title, snippet: { text: expect.any(String) } },
  })
  const index = (await pat.tool<{ items: { heading_id: string; title: string }[] }>('get_index', { handle })).structuredContent
  const section = index.items.find(item => item.title === '交換札の仕組み')!
  expect(section.heading_id).toBeTruthy()
  const list = (await pat.tool('list_nodes', { handle, heading: section.title })).structuredContent
  expect(list).toEqual(json(await pat.rest('GET', path + '/nodes?heading=' + encodeURIComponent(section.title))))
  expect(list).toMatchObject({ nodes: expect.arrayContaining([expect.objectContaining({ type: 'section', heading: section.title })]) })
  const cell = (await pat.tool<SearchResult>('search', byCell)).structuredContent.node_hits.find(hit => hit.document_key === money.key)!
  expect(cell.document_handle).toBe(handle)
  const cases = [
    ['get_document', { handle }, path + '/export?part=document'],
    ['get_document', { handle, part: 'metadata' }, path + '/export?part=metadata'],
    ['get_section', { handle, heading_id: section.heading_id }, path + '/section?heading_id=' + section.heading_id],
    ['get_node', { handle, node: cell.node_handle }, path + '/export?part=node&node=' + cell.node_handle],
  ] as const
  for (const [name, args, restPath] of cases) {
    await test.step(name + ' ' + restPath, async () => {
      const markdown = await pat.rest('GET', restPath + '&format=markdown')
      expect(markdown.status).toBe(200)
      expect(markdown.mediaType).toBe('text/markdown')
      expect(markdown.text.length).toBeGreaterThan(0)
      const defaultResult = await pat.tool<undefined>(name, args)
      expect(defaultResult.structuredContent).toBeUndefined()
      expect(defaultResult.content).toEqual([{ type: 'text', text: markdown.text }])

      const mixed = await pat.tool(name, { ...args, format: 'json_markdown' })
      expect(mixed.content).toEqual(defaultResult.content)
      expect(mixed.structuredContent).toMatchObject({ ...args, handle, key: money.key, revision })
      const structured = await pat.tool(name, { ...args, format: 'json' })
      expect(structured.structuredContent).toEqual(json(await pat.rest('GET', restPath + '&format=json')))
      expect(JSON.parse(structured.content[0].text)).toEqual(structured.structuredContent)
      for (const [format, mediaType] of [['text', 'text/plain'], ['html', 'text/html']] as const) {
        const exported = await pat.rest('GET', restPath + '&format=' + format)
        expect(exported.status).toBe(200)
        expect(exported.mediaType).toBe(mediaType)
        const result = await pat.tool<undefined>(name, { ...args, format })
        expect(result.structuredContent).toBeUndefined()
        expect(result.content).toEqual([{ type: 'text', text: exported.text }])
      }
    })
  }
  for (const [name, args, fragment] of [
    ['search', byId, money.title], ['get_index', { handle }, section.title],
    ['get_handle', { handle }, money.title], ['list_nodes', { handle }, cell.node_handle],
    ['list_document_relations', { handle, relation: 'hierarchy' }, 'スプライトの文化'],
    ['resolve_document', { key: money.key }, money.key],
  ] as const) {
    const mixed = await pat.tool(name, args)
    expect(mixed.structuredContent).toBeDefined()
    const structured = await pat.tool(name, { ...args, format: 'json' })
    const expected = mixed.structuredContent as Record<string, unknown>
    expect(structured.structuredContent).toEqual({
      ...expected, ...(Object.hasOwn(expected, 'expires_at') ? { expires_at: expect.any(Number) } : {}),
    })
    expect(JSON.parse(structured.content[0].text)).toEqual(structured.structuredContent)
    const markdown = await pat.tool<undefined>(name, { ...args, format: 'markdown' })
    expect(markdown.structuredContent).toBeUndefined()
    expect(markdown.content[0].text.replace(/expires_at \d+$/, 'expires_at'))
      .toBe(mixed.content[0].text.replace(/expires_at \d+$/, 'expires_at'))
    const text = await pat.tool<undefined>(name, { ...args, format: 'text' })
    expect(text.structuredContent).toBeUndefined()
    expect(text.content[0].text).toContain(fragment)
  }
})
