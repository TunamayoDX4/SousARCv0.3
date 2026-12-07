import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { externalApiOperations, externalApiRelations, externalApiRequest, verifyExternalApi } from '../src/auth/externalApi.ts'
import { oauthReturn } from '../src/auth/oauthReturn.ts'

const fields = { handle: 'doc', node: 'node', heading: '', format: 'json', part: 'node' }

test('HTTP verifier covers the public REST operations and relation kinds in OpenAPI', () => {
  const { paths } = JSON.parse(readFileSync(new URL('../../doc/implement/external-api.openapi.json', import.meta.url), 'utf8'))
  const methods = new Set(['get', 'query', 'post', 'patch', 'put', 'delete', 'head', 'options', 'trace'])
  const documented = Object.entries(paths).flatMap(([path, operations]) =>
    Object.keys(operations as object).filter(method => methods.has(method)).map(method => method.toUpperCase() + ' ' + path))
  assert.deepEqual(
    Object.values(externalApiOperations).map(({ method, path }) => method + ' ' + path).sort(),
    documented.sort(),
  )
  const relation = paths['/documents/{h}/relations'].get.parameters.find((param: { name: string }) => param.name === 'relation')
  assert.deepEqual(Object.keys(externalApiRelations).sort(), [...relation.schema.enum].sort())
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
