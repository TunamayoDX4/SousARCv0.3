import assert from 'node:assert/strict'
import { test } from 'node:test'
import { BookSearchClient } from '../src/reader/bookSearch.ts'
import type { SearchInput } from '../src/reader/searchTypes.ts'

const book = '00000000-0000-0000-0000-000000000001'
const workshop = '00000000-0000-0000-0000-000000000002'
const empty = { hits: [], incomplete: false }
const json = () => Response.json(empty)

test('uses the same credentialed JSON QUERY for each scope when Worker is unavailable', async t => {
  const requests: object[] = []
  t.mock.method(globalThis, 'fetch', async (...[path, options]: Parameters<typeof fetch>) => {
    assert.equal(path, '/api/v1/search')
    assert.ok(options)
    assert.equal(options.method, 'QUERY')
    assert.equal(options.credentials, 'same-origin')
    assert.equal(options.cache, 'no-store')
    assert.equal(options.mode, 'cors')
    assert.equal(options.redirect, 'error')
    const headers = new Headers(options.headers)
    assert.equal(headers.get('X-SousARC-CSRF'), '1')
    assert.equal(headers.get('Content-Type'), 'application/json')
    assert.ok(typeof options.body === 'string')
    requests.push(JSON.parse(options.body))
    return json()
  })
  const methods = new Map([['exact', 2], ['bm25', 1.25]])
  const client = new BookSearchClient()
  const signal = new AbortController().signal
  assert.deepEqual(await client.search({ query: '交換札' }, signal), empty)
  await client.search({ query: '交換札', workshop, methods: { exact: 1 } }, signal)
  await client.search({ condition: { term: '交換札' }, book, workshop, preprocess: 'lindera',
    methods: methods as unknown as SearchInput['methods'] }, signal)
  await client.search({ condition: { and: [{ term: '交換札' }, { not: { term: '廃止' } }] }, book, fields: ['table'] }, signal)
  assert.deepEqual(requests, [
    { query: '交換札' },
    { query: '交換札', workshop, methods: { exact: 1 } },
    { condition: { term: '交換札' }, book, workshop, preprocess: 'lindera', methods: { exact: 2, bm25: 1.25 } },
    { condition: { and: [{ term: '交換札' }, { not: { term: '廃止' } }] }, book, fields: ['table'] },
  ])
  client.dispose()
})

test('disposal and caller abort prevent an in-flight response from being delivered', async t => {
  const response = Promise.withResolvers<Response>()
  t.mock.method(globalThis, 'fetch', () => response.promise)
  const client = new BookSearchClient()
  const controller = new AbortController()
  const cancelled = client.search({ query: 'old' }, controller.signal)
  controller.abort()
  const disposed = client.search({ query: 'new' }, new AbortController().signal)
  client.dispose()
  response.resolve(json())
  await assert.rejects(cancelled, { name: 'AbortError' })
  await assert.rejects(disposed, { name: 'AbortError' })
  await assert.rejects(client.search({ query: 'closed' }, new AbortController().signal), { name: 'AbortError' })
})

test('a 401 rejects the request and closes the client for the session', async t => {
  const fetch = t.mock.method(globalThis, 'fetch', async () => new Response(null, { status: 401 }))
  const client = new BookSearchClient()
  const signal = new AbortController().signal
  await assert.rejects(client.search({ query: 'expired' }, signal), { status: 401 })
  await assert.rejects(client.search({ query: 'retry' }, signal), { name: 'AbortError' })
  assert.equal(fetch.mock.callCount(), 1)
})

test('only source searches use Book snapshots when a local worker is available', async t => {
  const original = Object.getOwnPropertyDescriptor(globalThis, 'Worker')
  t.after(() => {
    if (original) Object.defineProperty(globalThis, 'Worker', original)
    else Reflect.deleteProperty(globalThis, 'Worker')
  })
  const local: SearchInput[] = []
  class Worker {
    onmessage?: (event: { data: { result: typeof empty } }) => void
    postMessage(job: { json: string }) {
      local.push(JSON.parse(job.json))
      this.onmessage?.({ data: { result: empty } })
    }
    terminate() {}
  }
  Object.defineProperty(globalThis, 'Worker', { configurable: true, value: Worker })
  const remote: SearchInput[] = []
  t.mock.method(globalThis, 'fetch', async (...[path, options]: Parameters<typeof fetch>) => {
    assert.equal(path, '/api/v1/search')
    assert.equal(options?.method, 'QUERY')
    assert.ok(typeof options?.body === 'string')
    remote.push(JSON.parse(options.body))
    return json()
  })
  const client = new BookSearchClient()
  const signal = new AbortController().signal
  const input = { query: '青葉', book, workshop }
  await client.search(input, signal)
  await client.search({ ...input, resolution: 'resolved' }, signal)
  await client.search({ ...input, resolution: 'source' }, signal)
  client.dispose()
  assert.deepEqual(local, [input, { ...input, resolution: 'source' }])
  assert.deepEqual(remote, [{ ...input, resolution: 'resolved' }])
})
