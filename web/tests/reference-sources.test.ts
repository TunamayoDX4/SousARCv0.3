import assert from 'node:assert/strict'
import { test } from 'node:test'
import { ReaderHttpError } from '../src/reader/api.ts'
import { initialTabs, openEntryTab } from '../src/reader/tabs.ts'
import type { EditableBody, Entry } from '../src/reader/types.ts'
import { readReferenceSource, ReferenceSources, resolveOutline, type SourceUsage } from '../src/references/sources.ts'
import type { ReferenceSource, ReferenceStep } from '../src/references/types.ts'

const a = '01900123-4567-7000-8000-000000000001'
const b = '01900123-4567-7000-8000-000000000002'
const body: EditableBody = {
  schema_version: 11,
  'doc-root': { type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '本文' }, children: [] },
}
const first = { key: a, version: 'v1', title: '一', body }
const second = { key: b, version: 'v2', title: '二', body: null }
const signal = new AbortController().signal
const capacity = 16 * 1024 * 1024
const afterFirst = capacity - Buffer.byteLength(JSON.stringify(first.title)) - Buffer.byteLength(JSON.stringify(first.body))
const done: ReferenceStep = { results: { ref: { blocks: [body['doc-root']] } }, needed: [] }

test('a worker uses its supplied mount for source reads and version checks', async t => {
  const paths: string[] = []
  t.mock.method(globalThis, 'fetch', async (path: string, init: RequestInit) => {
    paths.push(path)
    return Response.json({ sources: JSON.parse(String(init.body)).check ? [] : [first] })
  })
  const sources = new ReferenceSources(undefined, undefined, undefined, '/apps/arc')
  await sources.read([a], signal)
  await sources.check(signal)
  assert.deepEqual(paths, ['/apps/arc/api/v1/reference-sources', '/apps/arc/api/v1/reference-sources'])
})

test('one visible batch shares sources, resolves transitively and verifies all versions before returning', async t => {
  const requests: unknown[] = []
  const replies = [[first], [second], [], []]
  t.mock.method(globalThis, 'fetch', async (url: string, init: RequestInit) => {
    assert.equal(url, '/api/v1/reference-sources')
    assert.equal(init.method, 'QUERY')
    assert.equal(init.cache, 'no-store')
    assert.equal(init.credentials, 'same-origin')
    assert.equal(init.redirect, 'error')
    assert.equal(new Headers(init.headers).get('X-SousARC-CSRF'), '1')
    assert.equal(init.signal, signal)
    requests.push(JSON.parse(String(init.body)))
    return Response.json({ sources: replies.shift() })
  })
  const sources = new ReferenceSources()
  const free = t.mock.fn()
  const inputs: ReferenceSource[][] = []
  const steps = [{ needed: [a, a], results: {} }, { needed: [b], results: {} }, done]
  const result = await sources.resolve({
    step(values) { inputs.push(values); return steps.shift()! }, free,
  }, signal)
  assert.deepEqual(result, done)
  assert.deepEqual(inputs, [[], [first], [second]])
  // Another reference scrolled into view in the same document.
  await sources.resolve({ step: values => values.length ? done : { needed: [a], results: {} }, free }, signal)
  const check = { keys: [], check: { [a]: 'v1', [b]: 'v2' } }
  assert.deepEqual(requests, [{ keys: [a], bytes: capacity }, { keys: [b], bytes: afterFirst }, check, check])
  assert.equal(free.mock.callCount(), 2)
})

test('a local index needs no dependency requests and a failed final check rejects the entire projection', async t => {
  const fetcher = t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) =>
    JSON.parse(String(init.body)).check ? new Response(null, { status: 409 }) : Response.json({ sources: [first] }))
  const free = t.mock.fn()
  const sources = new ReferenceSources()
  await sources.resolve({ step: () => done, free }, signal)
  assert.equal(fetcher.mock.callCount(), 0)
  await assert.rejects(sources.resolve({ step: values => values.length ? done : { needed: [a], results: {} }, free }, signal),
    (error: unknown) => error instanceof ReaderHttpError && error.status === 409)
  await sources.read([a], signal)
  assert.equal(fetcher.mock.callCount(), 3, 'a failed check evicts the old body before the next read')
  assert.equal(free.mock.callCount(), 2)
})

test('the picker distinguishes authorized empty bodies from inaccessible or mismatched sources and ignores late responses', async t => {
  const responses = [[second], [], [{ key: b }], [first], [second]]
  const fetcher = t.mock.method(globalThis, 'fetch', async () => Response.json({ sources: responses.shift() }))
  assert.equal(await readReferenceSource(b, signal), null)
  await assert.rejects(readReferenceSource(b, signal), /参照先を利用できません/)
  await assert.rejects(readReferenceSource(b, signal), /Unexpected source/)
  const controller = new AbortController()
  const request = readReferenceSource(b, controller.signal)
  controller.abort()
  await assert.rejects(request, { name: 'AbortError' })
  assert.equal(fetcher.mock.callCount(), 5)
})

test('a worker stops before exceeding the dependency limit', async t => {
  const fetcher = t.mock.method(globalThis, 'fetch')
  const free = t.mock.fn()
  await assert.rejects(new ReferenceSources().resolve({
    step: () => ({ needed: Array.from({ length: 33 }, (_, i) => String(i)), results: {} }), free,
  }, signal), RangeError)
  assert.equal(fetcher.mock.callCount(), 0)
  assert.equal(free.mock.callCount(), 1)
})

test('the return point of a link in imported text is independent of its destination', () => {
  const page: Entry = { key: a, kind: 'page', title: '章', workshop: 'w', parent: null, id: null, scope: null }
  const start = openEntryTab(initialTabs(), 1, page, 'w', null)
  const anchor = 'AAAAAAAAAAA', returnTo = 'QgAAAAAAAAQ'
  const linked = openEntryTab(start, 1, { ...page, key: b }, 'w', anchor, false, { returnTo })
  assert.deepEqual(linked.tabs[0].referenceReturn, { key: a, anchor: returnTo })
  assert.deepEqual(linked.tabs[0].anchorRequest, { anchor })
  const source = openEntryTab(start, 1, { ...page, key: b }, 'w', anchor, false, { returnTo, target: 'source' })
  assert.deepEqual(source.tabs[0].referenceReturn, linked.tabs[0].referenceReturn)
  assert.deepEqual(source.tabs[0].anchorRequest, { anchor, target: 'source' })
  const back = openEntryTab(linked, 1, page, 'w', linked.tabs[0].referenceReturn!.anchor, false, { target: 'insertion' })
  assert.deepEqual(back.tabs[0].anchorRequest, { anchor: returnTo, target: 'insertion' })
  assert.equal(back.tabs[0].referenceReturn, undefined)
})

test('the 33rd lazy source and oversized batches preserve earlier authorized results and their final check', async t => {
  const saved = [first, ...Array.from({ length: 30 }, (_, i) => ({ key: 'inaccessible' + i }))]
  const requests: unknown[] = []
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    const body = JSON.parse(String(init.body))
    requests.push(body)
    if (body.check) return Response.json({ sources: [] })
    if (body.keys.includes(b)) return new Response(null, { status: 413 })
    return Response.json({ sources: saved })
  })
  const sources = new ReferenceSources()
  const keys = saved.map(row => row.key)
  await sources.read(keys, signal)
  const rows = await sources.read([a, b, 'excess'], signal)
  assert.deepEqual(rows, [first, { key: b, limited: true }, { key: 'excess', limited: true }])
  assert.deepEqual(await sources.read([a, b], signal), rows.slice(0, 2))
  await sources.check(signal)
  assert.deepEqual(requests, [{ keys, bytes: capacity }, { keys: [b], bytes: afterFirst }, { keys: [], check: { [a]: 'v1' } }])
})

test('an oversized sibling does not discard smaller sources or report them revoked', async t => {
  const limited = { key: b, limited: true }
  const denied = t.mock.fn()
  const requests: unknown[] = []
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    const query = JSON.parse(String(init.body))
    requests.push(query)
    return Response.json({ sources: query.check ? [] : [limited, first] })
  })
  const sources = new ReferenceSources(denied)
  assert.deepEqual(await sources.read([b, a], signal), [limited, first])
  assert.deepEqual(await sources.read([b, a], signal), [limited, first])
  await sources.check(signal)
  assert.equal(denied.mock.callCount(), 0)
  assert.deepEqual(requests, [{ keys: [b, a], bytes: capacity }, { keys: [], check: { [a]: 'v1' } }])
})

test('a size marker never carries text, a version or a body', async t => {
  let row: unknown
  t.mock.method(globalThis, 'fetch', async () => Response.json({ sources: [row] }))
  for (row of [{ ...first, limited: true }, { key: a, title: 'private', limited: true }, { key: a, limited: false }]) {
    await assert.rejects(new ReferenceSources().read([a], signal), /Unexpected source/)
  }
  row = { key: a, limited: true }
  await assert.rejects(readReferenceSource(a, signal), RangeError)
})

test('picker drops its choices on denial or version change, and rejects a concurrent stale response', async t => {
  let row: ReferenceSource = first
  let status = 200
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    const request = JSON.parse(String(init.body))
    if (!request.check) return Response.json({ sources: [row] })
    return status === 200 ? Response.json({ sources: [] }) : new Response(null, { status })
  })
  const watcher = new AbortController()
  const invalidate = t.mock.fn()
  await readReferenceSource(a, watcher.signal, invalidate)
  await readReferenceSource(a, signal)
  row = { key: b }
  await assert.rejects(readReferenceSource(b, signal))
  assert.equal(invalidate.mock.callCount(), 0)
  row = { ...first, version: 'v3' }
  await readReferenceSource(a, signal)
  assert.equal(invalidate.mock.callCount(), 1)
  watcher.abort()
  for (const rejection of [403, 404, 409]) {
    const controller = new AbortController()
    const drop = t.mock.fn()
    await readReferenceSource(a, controller.signal, drop)
    status = rejection
    await assert.rejects(readReferenceSource(a, signal), { status })
    status = 200
    assert.equal(drop.mock.callCount(), 1)
    controller.abort()
  }
  const pending = readReferenceSource(a, signal)
  row = { key: a }
  await assert.rejects(readReferenceSource(a, signal))
  await assert.rejects(pending, /参照先を利用できません/)
  assert.equal(invalidate.mock.callCount(), 1)
})

test('a batch tracks indirect sources without attaching them to an unrelated table of contents', async t => {
  const child = { type: 'block_reference', key: 'QgAAAAAAAAQ', ref: { kind: 'index', document: b } } as const
  const parent = { type: 'block_reference', key: 'QgAAAAAAAAg', ref: { kind: 'snippet', document: a } } as const
  const separate = { ...child, key: 'QgAAAAAAAAM', ref: { kind: 'index', document: a } } as const
  const nested = { ...body, 'doc-root': { ...body['doc-root'], children: [child] } }
  t.mock.method(globalThis, 'fetch', async () => Response.json({ sources: [{ ...first, body: nested }, second] }))
  const sources = new ReferenceSources()
  await sources.read([a, b], signal)
  assert.deepEqual(sources.dependencies([parent, separate], { [a]: 'v1', [b]: 'v2' }, { documentKey: '', body }), {
    [parent.key]: [a, b], [separate.key]: [a],
  })
})

test('inline dependencies include paragraphs and ordinary cells read by formulas in another table', async t => {
  const c = '01900123-4567-7000-8000-000000000003'
  const input = (key: string, document: string) => ({
    type: 'inline_reference', key, ref: { kind: 'import', document, export_id: 'export' },
  } as const)
  const saved: EditableBody = {
    schema_version: 13,
    'doc-root': { ...body['doc-root'], children: [
      { type: 'paragraph', key: 'paragraph', children: [input('in-text', b)] },
      { type: 'table', header: { metadata: { key: 'inputs' }, settings: {} }, body: { rows: [
        { type: 'table_row', key: 'row', cols: [
          { type: 'table_cell', key: 'cell', children: [input('in-cell', c)] },
        ] },
      ] } },
    ] },
  }
  t.mock.method(globalThis, 'fetch', async () => Response.json({ sources: [{ ...first, body: saved }] }))
  const sources = new ReferenceSources()
  await sources.read([a], signal)
  const refs = [input('total', a), input('other', b)]
  assert.deepEqual(sources.dependencies(refs, { [a]: '1', [b]: '2', [c]: '3' }, { documentKey: '', body }), {
    total: [a, b, c], other: [b],
  })
})

test('indirect formula inputs follow each output and cell without invalidating a separate result', async t => {
  const [c, d, e] = ['3', '4', '5'].map(n => b.slice(0, -1) + n)
  const input = (document: string) => ({ kind: 'import', document, export_id: a } as const)
  const formula = (key: string) => ({
    key, kind: 'number', formula: { language_version: 4, source: 'selected().number()', input: input(key) },
  } as const)
  const saved: EditableBody = {
    schema_version: 15,
    'doc-root': { ...body['doc-root'], children: [
      { type: 'block_function', key: 'block', outputs: [formula(b), formula(c)] },
      { type: 'paragraph', key: 'paragraph', children: [{ type: 'inline_function', key: 'inline', outputs: [formula(d)] }] },
      { type: 'table', header: { metadata: { key: 'table' }, settings: {} }, body: { rows: [
        { type: 'table_row', key: 'row', cols: [{ type: 'function_cell', key: 'cell', formula: formula(e).formula }] },
      ] } },
    ] },
  }
  t.mock.method(globalThis, 'fetch', async () => Response.json({ sources: [{ ...first, body: saved }] }))
  const sources = new ReferenceSources()
  await sources.read([a], signal)
  const refs = [a, b].map(key => ({ type: 'inline_reference', key, ref: input(key) } as const))
  const versions = Object.fromEntries([a, b, c, d, e].map(key => [key, '1']))
  assert.deepEqual(sources.dependencies(refs, versions, { documentKey: '', body }), {
    [a]: [a, b, c, d, e], [b]: [b],
  })
})

test('draft outlines finish on the first step or stop without ever using the network', t => {
  const fetcher = t.mock.method(globalThis, 'fetch', () => assert.fail('unexpected fetch'))
  const free = t.mock.fn()
  assert.equal(resolveOutline({ step: rows => { assert.deepEqual(rows, []); return done }, free }), done)
  assert.throws(() => resolveOutline({ step: () => ({ needed: [a], results: {} }), free }), /external sources/)
  assert.equal(free.mock.callCount(), 2)
  assert.equal(fetcher.mock.callCount(), 0)
})

test('restarting a timed-out worker preserves the document and byte limits and verifies earlier versions', async t => {
  const requests: unknown[] = []
  const rows = [first, ...Array.from({ length: 30 }, (_, i) => ({ key: 'unavailable' + i }))]
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    const query = JSON.parse(String(init.body))
    requests.push(query)
    if (query.check) return new Response(null, { status: 409 })
    return Response.json({ sources: query.keys.includes(a) ? rows : [second] })
  })
  let usage: SourceUsage | undefined
  const initial = new ReferenceSources(() => {}, undefined, value => { usage = structuredClone(value) })
  await initial.read(rows.map(row => row.key), signal)
  const denied = t.mock.fn()
  const restarted = new ReferenceSources(denied, usage)
  assert.deepEqual(await restarted.read([b, 'excess'], signal), [second, { key: 'excess', limited: true }])
  await assert.rejects(restarted.check(signal), { status: 409 })
  assert.deepEqual(requests.slice(1), [{ keys: [b], bytes: afterFirst }, { keys: [], check: { [a]: 'v1', [b]: 'v2' } }])
  assert.deepEqual(denied.mock.calls.map(call => call.arguments), [[[a, b]]])
})

test('mixed denied, limited and verified sources keep separate outcomes when a later check fails', async t => {
  const limited = { key: 'large', limited: true }
  const rows = [first, { key: b }, limited]
  const requests: unknown[] = []
  let status = 200
  t.mock.method(globalThis, 'fetch', async (_url: string, init: RequestInit) => {
    const query = JSON.parse(String(init.body))
    requests.push(query)
    if (query.check && status !== 200) return new Response(null, { status })
    return Response.json({ sources: query.check ? [] : rows })
  })
  const denied = t.mock.fn()
  const sources = new ReferenceSources(denied)
  const keys = rows.map(row => row.key)
  const versions = {}
  const session = {
    step(values: ReferenceSource[]) {
      if (!values.length) return { needed: keys, results: {} }
      assert.deepEqual(values, rows)
      return done
    },
    free: t.mock.fn(),
  }
  await sources.resolve(session, signal, versions)
  assert.deepEqual(versions, { [a]: 'v1' })
  for (status of [500, 413]) await assert.rejects(sources.resolve(session, signal), { status })
  assert.equal(session.free.mock.callCount(), 3)
  assert.deepEqual(denied.mock.calls.map(call => call.arguments), [[[b]]])
  assert.deepEqual(requests.slice(1), Array(3).fill({ keys: [], check: { [a]: 'v1' } }))
})
