import assert from 'node:assert/strict'
import { test } from 'node:test'
import { callMcpTool, listMcpTools, mcpReadExample, mcpSessionChange, mcpSessionExample, requestMcpResource } from '../src/auth/mcpVerifier.ts'

const bearer = 'sarc_mcp_verifier-test'
const search = { name: 'search', inputSchema: {
  type: 'object', properties: { query: { type: 'string' } }, additionalProperties: false,
} }
const negotiate = { protocolVersion: '2025-06-18' as const, capabilities: { tools: {} }, serverInfo: { name: 'search', version: '1.0.0' } }

type FetchArgs = Parameters<typeof globalThis.fetch>
type Message = { jsonrpc: string; method: string; id?: string; params?: unknown }
function message(options: RequestInit | undefined): Message {
  const body = options?.body
  assert.ok(typeof body === 'string')
  return JSON.parse(body)
}

function rpc(request: Message, result: object) {
  return Response.json({ jsonrpc: '2.0', id: request.id, result })
}

test('MCP discovers only the tools advertised to the supplied token and sends the negotiated version', async t => {
  const signal = new AbortController().signal
  const fetch = t.mock.method(globalThis, 'fetch', async (...[path, options]: FetchArgs) => {
    const request = message(options)
    assert.equal(path, '/api/v1/mcp')
    assert.equal(options?.method, 'POST')
    assert.equal(options?.credentials, 'omit')
    assert.equal(options?.redirect, 'manual')
    assert.equal(options?.mode, 'same-origin')
    assert.equal(options?.referrerPolicy, 'strict-origin')
    assert.equal(options?.cache, 'no-store')
    assert.equal(options?.signal, signal)
    const headers = new Headers(options?.headers)
    assert.equal(headers.get('Authorization'), 'Bearer ' + bearer)
    assert.equal(headers.get('Content-Type'), 'application/json')
    assert.equal(headers.get('Accept'), 'application/json, text/event-stream')
    assert.equal(request.jsonrpc, '2.0')
    if (request.method === 'initialize') {
      assert.equal(headers.get('MCP-Protocol-Version'), null)
      assert.match(request.id ?? '', /\S/)
      assert.deepEqual(request.params, {
        protocolVersion: '2025-11-25', capabilities: {}, clientInfo: { name: 'sousarc-verifier', version: '0.3.0' },
      })
      return rpc(request, negotiate)
    }
    assert.equal(headers.get('MCP-Protocol-Version'), negotiate.protocolVersion)
    if (request.method === 'notifications/initialized') {
      assert.deepEqual(request, { jsonrpc: '2.0', method: 'notifications/initialized' })
      return new Response(null, { status: 202 })
    }
    if (request.method === 'tools/list') return rpc(request, { tools: [search] })
    assert.equal(request.method, 'tools/call')
    assert.deepEqual(request.params, { name: 'search', arguments: { query: '本文' } })
    return rpc(request, { content: [{ type: 'text', text: '<img src=x>' + bearer }] })
  })
  const discovery = await listMcpTools(' ' + bearer + ' ', signal)
  assert.deepEqual(discovery.connection, { version: negotiate.protocolVersion, resources: false, tools: [search] })
  assert.match(discovery.response.body, /"inputSchema"/)
  assert.ok(discovery.connection)
  const response = await callMcpTool(bearer, signal, discovery.connection.version, discovery.connection.tools[0], '{"query":"本文"}')
  assert.equal(response.label, 'tools/call · HTTP 200')
  assert.match(response.body, /<img src=x>…/)
  assert.ok(!response.body.includes(bearer))
  const requests = fetch.mock.calls.map(({ arguments: [, options] }) => message(options))
  assert.deepEqual(requests.map(request => request.method), ['initialize', 'notifications/initialized', 'tools/list', 'tools/call'])
  assert.equal(new Set(requests.map(request => request.id).filter(Boolean)).size, 3)
})

test('MCP collects every advertised tool page and stops on a repeated cursor', async t => {
  const nextTool = { ...search, name: 'resolve_document' }
  let repeated = false
  t.mock.method(globalThis, 'fetch', async (...[, options]: FetchArgs) => {
    const request = message(options)
    if (request.method === 'initialize') return rpc(request, negotiate)
    if (request.method === 'notifications/initialized') return new Response(null, { status: 202 })
    assert.equal(request.method, 'tools/list')
    if (!request.params) return rpc(request, { tools: [search], nextCursor: 'next-page' })
    assert.deepEqual(request.params, { cursor: 'next-page' })
    return rpc(request, { tools: [nextTool], ...(repeated && { nextCursor: 'next-page' }) })
  })
  const signal = new AbortController().signal
  const complete = await listMcpTools(bearer, signal)
  assert.deepEqual(complete.connection?.tools, [search, nextTool])
  repeated = true
  const invalid = await listMcpTools(bearer, signal)
  assert.equal(invalid.connection, undefined)
  assert.match(invalid.response.label, /一覧の形式エラー/)
})

test('MCP separates HTTP, JSON-RPC and tool errors and redacts each response', async t => {
  const signal = new AbortController().signal
  const fetch = t.mock.method(globalThis, 'fetch', async (...[, options]: FetchArgs) => {
    const request = message(options)
    if (fetch.mock.callCount() === 0) return new Response('denied ' + bearer, { status: 401 })
    if (fetch.mock.callCount() === 1) {
      return Response.json({ jsonrpc: '2.0', id: request.id, error: { code: -32602, message: bearer } })
    }
    return rpc(request, { isError: true, content: [{ type: 'text', text: bearer }] })
  })
  const http = await listMcpTools(bearer, signal)
  assert.equal(http.connection, undefined)
  assert.equal(http.response.label, 'initialize · HTTP 401 · HTTP エラー')
  assert.equal(http.response.body, 'denied …')
  const rpcError = await callMcpTool(bearer, signal, '2025-11-25', search, '{}')
  assert.match(rpcError.label, /JSON-RPC エラー \(-32602\)/)
  assert.equal(JSON.parse(rpcError.body).error.message, '…')
  const toolError = await callMcpTool(bearer, signal, '2025-11-25', search, '{}')
  assert.equal(toolError.label, 'tools/call · HTTP 200 · ツール実行エラー')
  assert.equal(JSON.parse(toolError.body).result.content[0].text, '…')
})

test('MCP rejects invalid local input and stops when initialization fails or is aborted', async t => {
  const controller = new AbortController()
  const fetch = t.mock.method(globalThis, 'fetch', async (...[, options]: FetchArgs) => {
    const request = message(options)
    if (fetch.mock.callCount() === 0) return rpc(request, { protocolVersion: 'unsupported' })
    controller.abort()
    return rpc(request, negotiate)
  })
  await assert.rejects(listMcpTools('  ', controller.signal), /Bearer/)
  await assert.rejects(callMcpTool(bearer, controller.signal, '2025-11-25', search, '[]'), /JSON/)
  assert.equal(fetch.mock.callCount(), 0)
  const failure = await listMcpTools(bearer, controller.signal)
  assert.equal(failure.connection, undefined)
  assert.match(failure.response.label, /対応していない MCP プロトコル版/)
  await assert.rejects(listMcpTools(bearer, controller.signal), { name: 'AbortError' })
  assert.equal(fetch.mock.callCount(), 2)
})

test('MCP reads a matching streamed reply without waiting for the stream to close', async t => {
  t.mock.method(globalThis, 'fetch', async (...[, options]: FetchArgs) => {
    const request = message(options)
    const encoder = new TextEncoder()
    return new Response(new ReadableStream({
      start(controller) {
        controller.enqueue(encoder.encode('id: initial\r\ndata:\r\n\r\n'))
        controller.enqueue(encoder.encode('data: {"jsonrpc":"2.0","id":"other","result":{}}\n\n'))
        controller.enqueue(encoder.encode(`data: {"jsonrpc":"2.0","id":"${request.id}",\r`))
        controller.enqueue(encoder.encode('\ndata: "result":{"content":[]}}\r\n\r\n'))
      },
    }), { headers: { 'Content-Type': 'text/event-stream' } })
  })
  const response = await callMcpTool(bearer, AbortSignal.timeout(500), '2025-11-25', search, '{}')
  assert.equal(response.label, 'tools/call · HTTP 200')
  assert.deepEqual(JSON.parse(response.body).result, { content: [] })
})

test('MCP discovers browsing schemas, reuses its cursor revision and displays a mixed response', async t => {
  const tool = (name: string, properties: object) => ({ name, inputSchema: { type: 'object', properties } })
  const sessionCode = { type: 'string' }
  const manage = tool('manage_session', { session_code: sessionCode, action: { enum: ['create', 'status', 'list', 'close'] } })
  const move = tool('move_cursor', { session_code: sessionCode, base_revision: { type: 'integer' } })
  const index = tool('get_index', { session_code: sessionCode, format: { enum: ['json_markdown', 'text'] } })
  const code = 'test-reader:session-code'
  const state = { session_code: code, revision: 0, current: null }
  const markdown = '# 本文\n\n- 見出し\n' + bearer
  const fetch = t.mock.method(globalThis, 'fetch', async (...[, options]: FetchArgs) => {
    const request = message(options)
    if (request.method === 'initialize') return rpc(request, negotiate)
    if (request.method === 'notifications/initialized') return new Response(null, { status: 202 })
    if (request.method === 'tools/list') return rpc(request, { tools: [manage, move, index] })
    const { name, arguments: args } = request.params as { name: string; arguments: Record<string, unknown> }
    if (name === manage.name) return rpc(request, args.action === 'close' ? {} : { structuredContent: state })
    if (name === move.name) {
      assert.deepEqual(args, { session_code: code, action: 'open', base_revision: 0, key: 'doc' })
      return rpc(request, { content: [{ type: 'text', text: JSON.stringify({ ...state, revision: 1 }) }] })
    }
    assert.deepEqual(args, { session_code: code, format: 'json_markdown' })
    return rpc(request, { structuredContent: { items: [{ title: '見出し' }] }, content: [{ type: 'text', text: markdown }] })
  })

  const signal = new AbortController().signal
  const { connection } = await listMcpTools(bearer, signal)
  assert.deepEqual(connection?.tools, [manage, move, index])
  const empty = { code: '' }
  assert.deepEqual(mcpSessionExample(manage, empty), { action: 'create' })
  const created = await callMcpTool(bearer, signal, negotiate.protocolVersion, manage, '{"action":"create"}')
  const opened = mcpSessionChange(manage, empty, created.args, created.result, bearer)
  assert.deepEqual(opened, { code, revision: 0 })
  assert.ok(opened)
  assert.deepEqual(mcpSessionExample(move, opened), { session_code: code, action: 'open', base_revision: 0, key: '' })
  assert.equal(mcpSessionExample(search, opened), undefined)
  const moved = await callMcpTool(bearer, signal, negotiate.protocolVersion, move,
    JSON.stringify({ ...mcpSessionExample(move, opened), key: 'doc' }))
  const current = mcpSessionChange(move, opened, moved.args, moved.result, bearer)
  assert.deepEqual(current, { code, revision: 1 })
  assert.ok(current)
  const answer = await callMcpTool(bearer, signal, negotiate.protocolVersion, index,
    JSON.stringify({ ...mcpSessionExample(index, current), format: 'json_markdown' }))
  assert.equal(answer.text, '# 本文\n\n- 見出し\n…')
  assert.deepEqual(JSON.parse(answer.body).result.structuredContent, { items: [{ title: '見出し' }] })
  assert.ok(!answer.body.includes(bearer))
  const closed = await callMcpTool(bearer, signal, negotiate.protocolVersion, manage, JSON.stringify({ action: 'close', session_code: code }))
  assert.deepEqual(mcpSessionChange(manage, current, closed.args, closed.result, bearer), empty)
  assert.equal(mcpSessionChange(manage, empty, created.args, { structuredContent: { ...state, session_code: bearer } }, bearer), undefined)
  assert.equal(fetch.mock.callCount(), 7)
})

test('annotated tool examples follow the discovered schema and browsing context', () => {
  const tool = (name: string) => ({ name, inputSchema: { properties: { format: { enum: ['markdown', 'annotated'] }, session_code: {} } } })
  const options = { format: 'annotated', images: 'links', expand_collapses: false }
  const empty = { code: '' }
  assert.equal(mcpReadExample(search, empty, 'annotated'), undefined)
  assert.deepEqual(mcpReadExample(tool('get_document'), empty, 'annotated'), { handle: '', ...options })
  assert.deepEqual(mcpReadExample(tool('get_node'), empty, 'annotated'), { handle: '', node: '', ...options })
  assert.deepEqual(mcpReadExample(tool('get_section'), empty, 'annotated'), { handle: '', heading: '', ...options })
  assert.deepEqual(mcpReadExample(tool('get_section'), { code: 'app:code' }, 'annotated'), { session_code: 'app:code', ...options })
})

test('MCP reading examples use Markdown by default and support json_markdown for all document parts', () => {
  const inputSchema = { properties: { format: { enum: ['markdown', 'json_markdown'] } } }
  for (const name of ['get_document', 'get_section', 'get_node']) {
    const target = { handle: '', ...(name === 'get_section' && { heading: '' }), ...(name === 'get_node' && { node: '' }) }
    const tool = { name, inputSchema }
    const session = { code: 'desk:abc' }
    assert.deepEqual(mcpReadExample(tool, session), { ...target, format: 'markdown' })
    assert.deepEqual(mcpReadExample(tool, session, 'json_markdown'), { ...target, format: 'json_markdown' })
    assert.equal(mcpReadExample(tool, session, 'annotated'), undefined)
  }
})

test('get_documents forwards the ordered handles and displays each text block and structured metadata', async t => {
  const args = { handles: ['abcdefghijk', 'lmnopqrstuv'], resolution: 'source', strict: true }
  const structuredContent = { resolution: 'source', documents: [{ revision: '3' }, { revision: '5' }] }
  t.mock.method(globalThis, 'fetch', async (...[, options]: FetchArgs) => {
    const request = message(options)
    assert.deepEqual(request.params, { name: 'get_documents', arguments: args })
    return rpc(request, { structuredContent, content: ['# A', '# B'].map(text => ({ type: 'text', text })) })
  })
  const result = await callMcpTool(bearer, new AbortController().signal, negotiate.protocolVersion,
    { name: 'get_documents', inputSchema: {} }, JSON.stringify(args))
  assert.equal(result.text, '# A\n\n# B')
  assert.deepEqual(JSON.parse(result.body).result.structuredContent, structuredContent)
})

test('MCP uses the negotiated version for image operations and keeps encoded bytes out of exchanges', async t => {
  const signal = new AbortController().signal
  const asset = { name: 'asset_get', inputSchema: {} }
  const uri = 'sousarc://documents/AAAAAAAAAAE/revisions/12/images/AAAAAAAAAAc/vision'
  const encoded = btoa('sample pixels')
  const mimeType = 'image/png'
  t.mock.method(globalThis, 'fetch', async (...[path, options]: FetchArgs) => {
    const request = message(options)
    assert.equal(path, '/api/v1/mcp')
    assert.equal(options?.credentials, 'omit')
    assert.equal(options?.cache, 'no-store')
    if (request.method === 'initialize') return rpc(request, { ...negotiate, capabilities: { tools: {}, resources: {} } })
    assert.equal(new Headers(options?.headers).get('MCP-Protocol-Version'), negotiate.protocolVersion)
    if (request.method === 'notifications/initialized') return new Response(null, { status: 202 })
    if (request.method === 'tools/list') return rpc(request, { tools: [asset] })
    if (request.method === 'resources/list') {
      assert.equal(request.params, undefined)
      return rpc(request, { resources: [] })
    }
    if (request.method === 'resources/read') {
      assert.deepEqual(request.params, { uri })
      const result = { contents: [{ uri, blob: encoded, mimeType }] }
      return new Response('data: ' + JSON.stringify({ jsonrpc: '2.0', id: request.id, result }) + '\n\n',
        { headers: { 'Content-Type': 'text/event-stream' } })
    }
    assert.deepEqual(request.params, { name: 'asset_get', arguments: { uri, variant: 'stored' } })
    return rpc(request, { content: [{ type: 'image', data: encoded, mimeType }] })
  })
  const { connection } = await listMcpTools(bearer, signal)
  assert.ok(connection?.resources)
  const list = await requestMcpResource(bearer, signal, connection.version, 'resources/list', '')
  assert.deepEqual(list.result, { resources: [] })
  const read = await requestMcpResource(bearer, signal, connection.version, 'resources/read', ' ' + uri + ' ')
  const call = await callMcpTool(bearer, signal, connection.version, asset, JSON.stringify({ uri, variant: 'stored' }))
  for (const response of [read, call]) {
    assert.equal(response.image?.type, mimeType)
    assert.equal(await response.image?.text(), 'sample pixels')
    assert.equal(JSON.stringify(response).includes(encoded), false)
    assert.equal(response.body.includes(mimeType), true)
  }
})

test('MCP never previews or displays image bytes from errors, malformed blocks or incomplete responses', async t => {
  const encoded = btoa('private image')
  const block = { blob: encoded, mimeType: 'image/png' }
  const replies = [
    Response.json({ error: { message: bearer, data: encoded } }, { status: 403 }),
    new Response('{"blob":"' + encoded),
    new Response('data: ' + JSON.stringify({ id: 'other', result: { contents: [block] } }) + '\n\n',
      { headers: { 'Content-Type': 'text/event-stream' } }),
  ]
  t.mock.method(globalThis, 'fetch', async (...[, options]: FetchArgs) => {
    const request = message(options)
    return replies.shift() ?? rpc(request, { contents: [{ ...block, mimeType: 'image/svg+xml' }] })
  })
  for (const label of ['HTTP エラー', 'JSON-RPC 応答形式エラー', 'JSON-RPC 応答形式エラー', '画像の形式エラー']) {
    const response = await requestMcpResource(bearer, new AbortController().signal, '2025-11-25', 'resources/read', 'uri')
    assert.ok(response.label.endsWith(label))
    assert.equal(response.image, undefined)
    assert.equal(response.body.includes(encoded) || response.body.includes(bearer), false)
  }
})
