import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { validApiTokenName } from '../src/auth/api.ts'
import { externalApiDefinition, externalApiOperations, externalApiRelations, externalApiRequest, verifyExternalApi } from '../src/auth/externalApi.ts'
import { oauthReturn } from '../src/auth/oauthReturn.ts'

const fields = { handle: 'doc', node: 'node', heading: '', format: 'json', part: 'node' }

test('HTTP verifier covers the REST operations and relation kinds in OpenAPI and the browsing contract', () => {
  const { paths } = JSON.parse(readFileSync(new URL('../../doc/implement/external-api.openapi.json', import.meta.url), 'utf8'))
  const methods = new Set(['get', 'query', 'post', 'patch', 'put', 'delete', 'head', 'options', 'trace'])
  const documented = Object.entries(paths).flatMap(([path, operations]) =>
    Object.keys(operations as object).filter(method => methods.has(method)).map(method => method.toUpperCase() + ' ' + path))
  const browsing = [
    'GET /documents/{h}/index',
    'POST /sessions', 'GET /sessions', 'GET /sessions/{code}', 'DELETE /sessions/{code}',
    'PATCH /sessions/{code}/cursor', 'QUERY /sessions/{code}/search', 'OPTIONS /sessions/{code}/search',
    ...['', '/index', '/relations', '/export', '/nodes', '/nodes/{n}', '/section'].map(suffix => 'GET /sessions/{code}/current' + suffix),
  ]
  assert.deepEqual(
    Object.values(externalApiOperations).map(({ method, path }) => method + ' ' + path).sort(),
    [...new Set([...documented, ...browsing])].sort(),
  )
  const relation = paths['/documents/{h}/relations'].get.parameters.find((param: { name: string }) => param.name === 'relation')
  assert.deepEqual(Object.keys(externalApiRelations).sort(), [...new Set([...relation.schema.enum, 'children'])].sort())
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
    '/oauth/authorize?state=\n', '/?read=test',
  ]) assert.equal(oauthReturn(search(value)), null, value)
  assert.equal(oauthReturn(search(authorize) + '&oauth_return=' + encodeURIComponent(authorize)), null)
})

test('HTTP verifier uses v9 bodies and advertises the table search field', () => {
  const context = { handle: 'doc', revision: '1', tempId: 'tmp:reserved' }
  const session = { code: 'reader:AQID' }
  const example = externalApiDefinition('create').body!.example(context, fields, session)
  assert.deepEqual((example as { body: object }).body, {
    schema_version: 9,
    'doc-root': { type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '本文' }, children: [] },
  })
  assert.match(externalApiDefinition('search').body!.hint!, /\["table"\]/)
  assert.match(externalApiDefinition('sessionSearch').body!.hint!, /\["table"\]/)
  assert.match(externalApiDefinition('edit').body!.hint!, /header\.metadata\.key/)
  const { components: { schemas } } = JSON.parse(readFileSync(new URL('../../doc/implement/external-api.openapi.json', import.meta.url), 'utf8'))
  assert.equal(schemas.SSDF.properties.schema_version.const, 9)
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
