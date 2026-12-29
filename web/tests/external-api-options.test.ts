import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { ConnectionError, getIntegration, listApiTokens, listIntegrations, listOAuthGrants, validApiTokenName } from '../src/auth/api.ts'
import { externalApiDefinition, externalApiOperations, externalApiRelations, externalApiRequest, verifyExternalApi } from '../src/auth/externalApi.ts'
import { oauthReturn } from '../src/auth/oauthReturn.ts'

const fields = { handle: 'doc', node: 'node', heading: '', format: 'json', part: 'node' }

test('HTTP verifier covers the REST operations and relation kinds in OpenAPI and the browsing contract', () => {
  const { paths } = JSON.parse(readFileSync(new URL('../../doc/implement/external-api.openapi.json', import.meta.url), 'utf8'))
  const methods = new Set(['get', 'query', 'post', 'patch', 'put', 'delete', 'head', 'options', 'trace'])
  const documented = Object.entries(paths).flatMap(([path, operations]) =>
    Object.keys(operations as object).filter(method => methods.has(method)).map(method => method.toUpperCase() + ' ' + path))
  assert.deepEqual(
    Object.values(externalApiOperations).map(({ method, path }) => method + ' ' + path).sort(),
    documented.sort(),
  )
  const relation = paths['/documents/{h}/relations'].get.parameters.find((param: { name: string }) => param.name === 'relation')
  assert.deepEqual(Object.keys(externalApiRelations).sort(), relation.schema.enum.sort())
})

test('new and reissued PAT names accept exactly the URL-safe alphabet and length', () => {
  for (const name of ['a', 'Mixed09-._~', '~'.repeat(80)]) assert.equal(validApiTokenName(name), true, name)
  for (const name of ['', 'a'.repeat(81), ' abc', 'abc ', 'ab c', 'abc\n', '日本語', 'ab:c', 'a/b', 'a%20b']) {
    assert.equal(validApiTokenName(name), false, name)
  }
})

test('HTTP browsing requests encode session codes, heading IDs and index cursors', () => {
  const sessionCode = 'reader-app.~:AQID'
  const base = '/api/v1/external/sessions/reader-app.~%3AAQID'
  assert.deepEqual(externalApiRequest('sessionSearch', { sessionCode }), { method: 'QUERY', path: base + '/search' })
  assert.deepEqual(externalApiRequest('sessionSearchOptions', { sessionCode }), { method: 'OPTIONS', path: base + '/search' })
  assert.deepEqual(externalApiRequest('closeSession', { sessionCode }), { method: 'DELETE', path: base })
  assert.equal(externalApiRequest('sessionNode', { sessionCode, node: 'node/key' }).path, base + '/current/nodes/node%2Fkey')
  assert.throws(() => externalApiRequest('sessionStatus', {}), /閲覧セッションコード/)
  assert.equal(externalApiRequest('sessionCurrent', { sessionCode, include: ['snippet'] }).path, base + '/current?include=snippet')
  assert.equal(externalApiRequest('sessionRelations', { sessionCode, relation: 'children' }).path, base + '/current/relations?relation=children')
  assert.equal(externalApiRequest('sessionIndex', { sessionCode }).path, base + '/current/index')
  const index = new URL(externalApiRequest('sessionIndex', { sessionCode, levels: '1..=3', cursor: 'next&levels=5', indexFormat: 'text' }).path, 'https://sousarc.test')
  assert.equal(index.pathname, base + '/current/index')
  assert.deepEqual(Object.fromEntries(index.searchParams), { levels: '1..=3', cursor: 'next&levels=5', format: 'text' })
  const section = new URL(externalApiRequest('sessionSection', {
    sessionCode, sectionMode: 'id', heading_id: 'heading-id', heading: 'ignored', occurrence: '3',
  }).path, 'https://sousarc.test')
  assert.deepEqual(Object.fromEntries(section.searchParams), { heading_id: 'heading-id' })
  assert.equal(externalApiRequest('sessionSection', { sessionCode, sectionFormat: 'text' }).path, base + '/current/section?format=text')
  assert.equal(externalApiRequest('sessionExport', { sessionCode, format: 'text' }).path, base + '/current/export?format=text&part=document')
  assert.deepEqual(
    externalApiDefinition('moveCursor').body?.example({ handle: 'doc' }, {}, { code: sessionCode, revision: 4 }),
    { action: 'open', base_revision: 4, handle: 'doc' },
  )
})

test('HTTP verifier preserves Markdown and plaintext index responses and their pagination headers', async t => {
  const request = externalApiRequest('index', { handle: 'doc', indexFormat: 'markdown' })
  let contentType = 'text/markdown; charset=utf-8'
  t.mock.method(globalThis, 'fetch', async () => new Response('First\n\nSecond\n', {
    headers: { 'Content-Type': contentType, 'X-SousARC-Total': '51', 'X-SousARC-Next-Cursor': 'next-page' },
  }))
  for (const format of ['text/markdown; charset=utf-8', 'text/plain']) {
    contentType = format
    const result = await verifyExternalApi(request, 'test-token', undefined, new AbortController().signal)
    assert.deepEqual(result, { status: 200, body: 'First\n\nSecond\n', data: undefined, index: { total: '51', nextCursor: 'next-page' } })
  }
})

test('external API request paths keep user input in a path segment or query parameter', () => {
  const request = externalApiRequest('node', { ...fields, handle: '//example.org', node: 'key?foo=bar#fragment' })
  assert.deepEqual(request, {
    method: 'GET', path: '/api/v1/external/documents/%2F%2Fexample.org/nodes/key%3Ffoo%3Dbar%23fragment',
  })
  assert.throws(() => externalApiRequest('nodes', { ...fields, handle: '..' }))
  const exported = new URL(externalApiRequest('export', { ...fields, node: 'a&part=document' }).path, 'https://sousarc.test')
  assert.equal(exported.searchParams.get('part'), 'node')
  assert.equal(exported.searchParams.get('node'), 'a&part=document')
  const links = new URL(externalApiRequest('relations', {
    ...fields, relation: 'incoming_links', hops: ' 2..=3 ', include: ['description', 'snippet'], limit: '2', cursor: 'next&limit=100',
  }).path, 'https://sousarc.test')
  assert.deepEqual(Object.fromEntries(links.searchParams), {
    relation: 'incoming_links', hops: '2..=3', include: 'description,snippet', limit: '2', cursor: 'next&limit=100',
  })
  assert.equal(externalApiRequest('handle', fields).path, '/api/v1/external/handles/doc')
  const locator = new URL(externalApiRequest('locatorSsdf', {
    url: 'https://sousarc.test/?read=a%2Fb&key=foo', book_key: 'ignored',
  }).path, 'https://sousarc.test')
  assert.deepEqual(Object.fromEntries(locator.searchParams), { url: 'https://sousarc.test/?read=a%2Fb&key=foo' })
  const byKey = new URL(externalApiRequest('locatorSsdf', {
    locatorMode: 'key', key: ' book ', kind: 'page', book_key: ' b ', url: 'ignored',
  }).path, 'https://sousarc.test')
  assert.deepEqual(Object.fromEntries(byKey.searchParams), { key: 'book', kind: 'page', book_key: 'b' })
})

test('HTTP verifier previews the same request it sends and allows incomplete drafts in the preview', () => {
  assert.deepEqual(externalApiRequest('section', { handle: 'doc', heading: ' A&B ' }, true),
    externalApiRequest('section', { handle: 'doc', heading: ' A&B ' }))
  assert.equal(externalApiRequest('export', {}, true).path,
    '/api/v1/external/documents/{h}/export?format=markdown&part=document')
  assert.throws(() => externalApiRequest('export', {}), /文書ハンドル/)
  assert.throws(() => externalApiRequest('section', { handle: 'doc', heading: ' ' }), /見出し/)
})

test('HTTP verifier sends optional hop selectors and lets the server enforce its limit', () => {
  for (const hops of [undefined, '', '  ']) {
    const request = externalApiRequest('relations', { ...fields, hops })
    assert.equal(request.path, '/api/v1/external/documents/doc/relations?relation=hierarchy')
  }
  for (const hops of ['1', '12', '1..=1', '10..=12', '1&limit=100']) {
    const request = externalApiRequest('relations', { ...fields, hops })
    const url = new URL(request.path, 'https://sousarc.test')
    assert.deepEqual(Object.fromEntries(url.searchParams), { relation: 'hierarchy', hops })
  }
  assert.equal(externalApiRequest('handle', { ...fields, hops: '2' }).path, '/api/v1/external/handles/doc')
})

test('HTTP verifier preserves both legacy and multihop hierarchy payloads', async t => {
  const ancestor = { handle: 'abcdefghijk', kind: 'page', title: 'Parent' }
  const child = { handle: 'bcdefghijkl', kind: 'page', title: 'Child' }
  const grandchild = { handle: 'cdefghijklm', kind: 'page', title: 'Grandchild' }
  for (const [hops, payload] of [
    [undefined, { parent: ancestor, items: [child] }],
    ['2', { ancestors: [{ ...ancestor, hop: 1 }], items: [{ ...child, hop: 1 }, { ...grandchild, hop: 2 }] }],
  ] as const) {
    const request = externalApiRequest('relations', { ...fields, hops })
    const fetch = t.mock.method(globalThis, 'fetch', async () => Response.json(payload))
    try {
      const response = await verifyExternalApi(request, 'test-token', undefined, new AbortController().signal)
      assert.equal(response.status, 200)
      assert.deepEqual(JSON.parse(response.body), payload)
      assert.deepEqual(response.data, payload)
      assert.equal(fetch.mock.callCount(), 1)
    } finally {
      fetch.mock.restore()
    }
  }
})

test('invalid bearer or payload fails before sending a request', async () => {
  const signal = new AbortController().signal
  for (const operation of ['edit', 'update'] as const) {
    const request = externalApiRequest(operation, fields)
    await assert.rejects(verifyExternalApi(request, 'Bearer token', '{}', signal), /Bearer/)
    for (const source of ['[{}]', 'null', '{ invalid }']) {
      await assert.rejects(verifyExternalApi(request, 'token', source, signal), /JSON/)
    }
  }
})

test('login continuation permits only one relative authorize URL', () => {
  const search = (value: string) => '?' + new URLSearchParams({ oauth_return: value })
  const authorize = '/oauth/authorize?client_id=https%3A%2F%2Fapp.test%2Fmetadata&state=a%23b'
  assert.equal(oauthReturn(search(authorize)), authorize)
  for (const value of [
    'https://sousarc.test/oauth/authorize', '//sousarc.test/oauth/authorize', '/\\sousarc.test/oauth/authorize',
    '/oauth/%61uthorize', '/oauth/authorize/../other', '/oauth/authorize#fragment', '\t/oauth/authorize',
    '/oauth/authorize', '/oauth/authorize?', '/oauth/authorize?state=\n', '/apps/arc' + authorize, '/?read=test',
  ]) assert.equal(oauthReturn(search(value)), null, value)
  assert.equal(oauthReturn(search(authorize) + '&oauth_return=' + encodeURIComponent(authorize)), null)
})

test('HTTP verifier keeps the v10 default and describes v11 references, v12 formulas and explicit resolution', () => {
  const context = { handle: 'doc', revision: '1', tempId: 'tmp:reserved' }
  const session = { code: 'reader:AQID' }
  const example = externalApiDefinition('create').body!.example(context, fields, session)
  assert.deepEqual((example as { body: object }).body, {
    schema_version: 10,
    'doc-root': { type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '本文' }, children: [] },
  })
  assert.match(externalApiDefinition('search').body!.hint!, /\["table"\]/)
  assert.match(externalApiDefinition('sessionSearch').body!.hint!, /\["table"\]/)
  assert.match(externalApiDefinition('edit').body!.hint!, /header\.metadata\.key/)
  const { paths, components: { schemas } } = JSON.parse(readFileSync(new URL('../../doc/implement/external-api.openapi.json', import.meta.url), 'utf8'))
  assert.deepEqual(schemas.SSDF.properties.schema_version.enum, [9, 10, 11, 12, 13, 14, 15])
  assert.match(externalApiDefinition('create').body!.hint!, /language_version.*12/)
  const edit = externalApiOperations.edit.body.example(context, fields)
  assert.equal(edit.operations[0].node.key, context.tempId)
  assert.match(externalApiOperations.edit.body.hint, /式言語2.*v12/)
  assert.deepEqual(schemas.CellFormula.properties.language_version.enum, [1, 2, 3, 4])
  assert.ok(schemas.CellFormula.examples.some((example: { language_version: number; source: string }) =>
    example.language_version === 2 && example.source === 'sum(column(self, 0))'))
  assert.equal(schemas.SSDF.properties.metadata.properties.exports.maxItems, 256)
  assert.deepEqual(schemas.PreBodyFunctionNode.properties.type.not.enum, ['inline_function', 'block_function'])
  assert.equal(schemas.SSDF.allOf.at(-2).if.properties.schema_version.maximum, 13)
  assert.equal(schemas.SSDF.allOf.at(-1).if.properties.schema_version.maximum, 14)
  assert.equal(schemas.PreLanguage4Node.properties.outputs.items.$ref, '#/components/schemas/PreLanguage4Node')
  assert.deepEqual(schemas.CellFormula.properties.input.properties.kind.enum, ['import', 'retrieve'])
  assert.equal(schemas.CellFormula.dependentSchemas.input.properties.language_version.const, 4)
  assert.deepEqual(schemas.ResultTarget.required, ['kind', 'region', 'output'])
  assert.equal(schemas.ReferenceExport.properties.target.oneOf[1].$ref, '#/components/schemas/ResultTarget')
  assert.doesNotMatch(JSON.stringify(schemas.ReferenceTarget), /ResultTarget/)
  assert.equal(schemas.SSDF.allOf.at(-2).then.properties.metadata.properties.exports.items.properties.target.properties.kind.not.const, 'result')
  assert.deepEqual(schemas.EditFunctionOutput.required, ['kind', 'formula'])
  assert.equal(schemas.EditBodyFunction.properties.outputs.maxItems, 32)
  assert.equal(schemas.EditBodyFunction.then.properties.outputs.maxItems, 1)
  assert.ok(!schemas.EditTableCell.properties.children.items.allOf[1].properties.type.enum.includes('inline_function'))
  assert.equal(schemas.PreReferenceNode.properties.type.not.const, 'block_reference')
  assert.ok(schemas.EditNode.properties.type.enum.includes('block_reference'))
  assert.deepEqual(schemas.EditReference.required, ['type', 'ref'])
  assert.equal(schemas.EditReference.additionalProperties, false)
  assert.ok(schemas.EditNode.properties.type.enum.includes('inline_reference'))
  assert.deepEqual(schemas.EditInlineReference.properties.ref.properties.target.properties.kind.enum, ['cell', 'range'])
  assert.deepEqual(schemas.DocumentReference.oneOf[1].then.required, ['basis'])
  assert.ok(schemas.ReferenceDiagnostic.properties.issue.enum.includes('reselect'))
  assert.equal(schemas.SearchRequest.properties.resolution.$ref, '#/components/schemas/Resolution')
  assert.deepEqual(schemas.Resolution.enum, ['source', 'resolved'])
  assert.equal(schemas.Resolution.default, 'source')
  assert.deepEqual(schemas.AnnotatedDocument.dependentRequired, { sources: ['diagnostics'], diagnostics: ['sources'] })
  assert.deepEqual(schemas.ReadResolution.enum, ['resolved', 'source'])
  assert.equal(schemas.BatchExportRequest.properties.resolution.default, 'resolved')
  assert.equal(schemas.BatchExportRequest.properties.strict.default, false)
  assert.equal(schemas.BatchExportRequest.properties.handles.maxItems, 256)
  for (const path of ['/documents/{h}/export', '/sessions/{code}/current/export', '/documents/{h}/section', '/sessions/{code}/current/section']) {
    const param = paths[path].get.parameters.find((param: { name: string }) => param.name === 'resolution')
    assert.equal(param.schema.$ref, '#/components/schemas/ReadResolution')
    assert.equal(param.in, 'query')
  }
  for (const operation of ['search', 'sessionSearch'] as const) {
    assert.match(externalApiDefinition(operation).body!.hint!, /"resolution": "resolved"/)
    assert.ok(!('resolution' in externalApiDefinition(operation).body!.example(context, {}, session)))
  }
  assert.equal(schemas.SSDF.if.properties.schema_version.const, 9)
  assert.equal(schemas.LegacyNode.properties.type.not.const, 'function_cell')
  assert.deepEqual(schemas.EditFunctionCell.required, ['type', 'formula'])
  assert.equal(schemas.EditFunctionCell.additionalProperties, false)
  assert.equal(schemas.EditFunctionCell.properties.children, undefined)
  assert.deepEqual(schemas.CellFormula.required, ['language_version', 'source'])
  assert.deepEqual(schemas.CellFormula.properties.language_version.enum, [1, 2, 3, 4])
  const guard = schemas.SSDF.allOf[1]
  assert.equal(guard.if.properties.schema_version.maximum, 11)
  const ref = '#/components/schemas/PreLanguage2Node'
  assert.equal(guard.then.properties['doc-root'].$ref, ref)
  const nested = schemas.PreLanguage2Node.properties
  assert.equal(nested.formula.properties.language_version.const, 1)
  for (const list of [nested.children, nested.body.properties.rows, nested.cols]) assert.equal(list.items.$ref, ref)
  assert.equal(schemas.CellFormula.additionalProperties, false)
  assert.deepEqual(schemas.EditTable.required, ['type', 'header', 'body'])
  assert.deepEqual(schemas.EditTable.properties.header.required, ['metadata', 'settings'])
  assert.deepEqual(schemas.EditTable.properties.body.required, ['rows'])
  assert.deepEqual(schemas.EditTableRow.required, ['type', 'cols'])
  const cellContent = schemas.EditTableCell.properties.children
  assert.equal(cellContent.minItems ?? 0, 0)
  const cellTypes = cellContent.items.allOf[1].properties.type.enum
  assert.ok(cellTypes.includes('inline_image') && cellTypes.includes('text'))
  assert.ok(!cellTypes.includes('paragraph') && !cellTypes.includes('image'))
  assert.deepEqual(schemas.TableDummy.required, ['type', 'count'])
  assert.equal(schemas.TableDummy.additionalProperties, false)
  assert.ok(schemas.SearchField.enum.includes('table'))
})

test('PAT and OAuth grants allow omitted image and batch permissions but require read access when granted', async t => {
  const id = '019a8123-82bf-71a6-b604-eee850612a22'
  const grant = { id, name: 'client', kind: 'oauth', client_id: 'tool', resource: 'https://sousarc.test/api/v1/mcp',
    target: { kind: 'book', key: id }, expires_at: 2_000_000_000, write: true, read: true }
  let row: object = grant
  t.mock.method(globalThis, 'fetch', async (path: string) => Response.json(path.endsWith(id) ? row : {
    tokens: [row], grants: [row], items: [row], revision: '1', total: 1,
  }))
  const signal = new AbortController().signal
  const detail = (signal: AbortSignal) => getIntegration({ kind: 'oauth', id }, signal)
  for (const list of [listApiTokens, listOAuthGrants, listIntegrations, detail]) {
    for (const permission of ['images', 'batch_export']) {
      for (row of [grant, { ...grant, [permission]: true }, { ...grant, read: false, [permission]: false }]) await list(signal)
      for (row of [{ ...grant, [permission]: 'true' }, { ...grant, read: false, [permission]: true }]) {
        await assert.rejects(list(signal), ConnectionError)
      }
    }
  }
})

test('HTTP batch export uses QUERY with JSON and bearer, OPTIONS with neither', async t => {
  const path = '/api/v1/external/document-exports'
  const handle = 'abcdefghijk'
  const body = externalApiDefinition('batchExport').body!
  const example = body.example({ handle }, {}, { code: '' })
  assert.deepEqual(example, { root_handle: handle, resolution: 'resolved', strict: false })
  assert.match(body.hint!, /handles/)
  const signal = new AbortController().signal
  const payload = { resolution: 'source', documents: [{ markdown: '# 本文', revision: '2', diagnostics: [], source: null }] }
  const source = JSON.stringify({ handles: [handle], resolution: 'source' })
  t.mock.method(globalThis, 'fetch', async (url: string, options: RequestInit) => {
    assert.equal(url, path)
    assert.equal(options.credentials, 'omit')
    const headers = new Headers(options.headers)
    if (options.method === 'OPTIONS') {
      assert.equal(options.body, undefined)
      assert.equal(headers.has('Authorization'), false)
      return new Response(null, { status: 204, headers: { Allow: 'QUERY, OPTIONS', 'Accept-Query': 'application/json' } })
    }
    assert.equal(options.method, 'QUERY')
    assert.equal(headers.get('Authorization'), 'Bearer batch-token')
    assert.equal(headers.get('Content-Type'), 'application/json')
    assert.equal(options.body, source)
    return Response.json(payload)
  })
  const options = await verifyExternalApi(externalApiRequest('batchExportOptions', {}), '', undefined, signal)
  assert.equal(options.body, 'Allow: QUERY, OPTIONS\nAccept-Query: application/json')
  const response = await verifyExternalApi(externalApiRequest('batchExport', {}), 'batch-token', source, signal)
  assert.deepEqual(response.data, payload)
})

test('readable documents, nodes and sections default to resolved and allow source without changing structural reads', () => {
  const values = { handle: 'doc', sessionCode: 'reader:AQID', node: 'node', heading: '本文' }
  const source = { ...values, resolution: 'source' }
  for (const operation of ['export', 'sessionExport', 'section', 'sessionSection'] as const) {
    const section = operation === 'section' || operation === 'sessionSection'
    for (const part of section ? ['section'] : ['document', 'node']) {
      for (const format of ['markdown', 'html', 'text', 'annotated']) {
        const input = { ...values, part, format, sectionFormat: format }
        assert.doesNotMatch(externalApiRequest(operation, input).path, /resolution/)
        for (const resolution of ['resolved', 'source']) {
          const request = externalApiRequest(operation, { ...input, resolution })
          assert.equal(new URL(request.path, 'https://sousarc.test').searchParams.get('resolution'), resolution)
        }
      }
      assert.doesNotMatch(externalApiRequest(operation, { ...source, part, format: 'json' }).path, /resolution/)
    }
  }
  for (const operation of ['export', 'sessionExport'] as const) {
    assert.doesNotMatch(externalApiRequest(operation, { ...source, part: 'metadata' }).path, /resolution/)
  }
  for (const operation of ['ssdf', 'node', 'sessionNode'] as const) {
    assert.doesNotMatch(externalApiRequest(operation, source).path, /resolution/)
  }
})

test('annotated options are scoped to exports and sections including the browsing cursor', () => {
  const revision = '18446744073709551615'
  const options = { images: 'links', expand_collapses: 'true', expected_revision: revision }
  const inputs = { ...fields, sessionCode: 'app:code', sectionMode: 'title', heading: '本文', format: 'annotated', sectionFormat: 'annotated', ...options }
  for (const operation of ['export', 'sessionExport', 'section', 'sessionSection'] as const) {
    const query = (values: typeof inputs) => Object.fromEntries(new URL(externalApiRequest(operation, values).path, 'https://sousarc.test').searchParams)
    const scope = operation === 'export' || operation === 'sessionExport' ? { part: 'node', node: 'node' } : { heading: '本文' }
    assert.deepEqual(query(inputs), { ...scope, format: 'annotated', ...options })
    assert.deepEqual(query({ ...inputs, format: 'markdown', sectionFormat: 'markdown' }), { ...scope, format: 'markdown' })
  }
  for (const operation of ['export', 'sessionExport'] as const) {
    assert.throws(() => externalApiRequest(operation, { ...inputs, part: 'metadata' }), /文書かノード/)
  }
  assert.equal(externalApiRequest('node', inputs).path, '/api/v1/external/documents/doc/nodes/node')
  assert.equal(externalApiRequest('sessionSection', { sessionCode: 'app:code', sectionFormat: 'annotated' }).path,
    '/api/v1/external/sessions/app%3Acode/current/section?format=annotated&expand_collapses=false&images=metadata')
})

test('image requests require a document revision and display only MIME and size alongside the binary preview', async t => {
  assert.throws(() => externalApiRequest('image', fields), /文書の版/)
  const request = externalApiRequest('image', { ...fields, revision: '0' })
  assert.equal(request.path, '/api/v1/external/documents/doc/images/node?revision=0&variant=vision')
  assert.equal(externalApiRequest('image', { ...fields, node: 'n/a', revision: '12', variant: 'stored' }).path,
    '/api/v1/external/documents/doc/images/n%2Fa?revision=12&variant=stored')
  let type = 'image/webp'
  t.mock.method(globalThis, 'fetch', async () => new Response(new Uint8Array([255, 0, 1]), { headers: { 'Content-Type': type } }))
  const send = () => verifyExternalApi(request, 'test-token', undefined, new AbortController().signal)
  const result = await send()
  assert.equal(result.body, 'image/webp（3 バイト）')
  assert.equal(result.image?.type, type)
  assert.equal(result.image?.size, 3)
  type = 'image/svg+xml'
  assert.equal((await send()).image, undefined)
})
