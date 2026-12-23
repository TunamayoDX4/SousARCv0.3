import assert from 'node:assert/strict'
import { test, type TestContext } from 'node:test'
import type { Evaluation } from '../src/functions/values.ts'
import type { EditableBody } from '../src/reader/types.ts'
import { ReferenceClient, type Outcome } from '../src/references/client.ts'
import { reportSource } from '../src/references/observations.ts'
import type { ReferenceRequest } from '../src/references/reference.worker.ts'
import { blockDepths, localIndex, nextBatch } from '../src/references/subscriptions.ts'
import type { ReferenceNode, ReferenceResult } from '../src/references/types.ts'

const root = 'root'
const index = (key: string, document?: string): ReferenceNode =>
  ({ key, type: 'block_reference', ref: { kind: 'index', document } })
const local = index('L')
const a = index('A', 'a'), b = index('B', 'b'), c = index('C', 'c')
const snippet: ReferenceNode = { type: 'block_reference', key: 'S', ref: { kind: 'snippet', document: 'a' } }
function draft(title: string, nested = false): EditableBody {
  return {
    schema_version: 15,
    'doc-root': { type: 'section', anchor: root, heading: { level: 1, title }, children: [
      local, a, b, c, nested ? { type: 'quote', key: 'quote', children: [snippet] } : snippet,
    ] },
  }
}
const headings = (title: string): ReferenceResult =>
  ({ blocks: [], headings: [{ anchor: root, level: 1, depth: 0, title }] })
const unavailable = { blocks: [], issue: 'unavailable' }
const limit: ReferenceResult = { blocks: [], issue: 'limit' }
const evaluation: Evaluation = { languageVersion: 4, results: { result: { kind: 'number', text: '74' } } }

test('only top-level draft indexes bypass external validation, and list items count as separate ancestors', () => {
  assert.equal(localIndex(local, root), true)
  assert.equal(localIndex(index('E', root), root), true)
  assert.equal(localIndex(a, root), false)
  assert.equal(localIndex({ ...snippet, ref: { kind: 'snippet', document: root } }, root), false)
  const body = draft('一覧')
  body['doc-root'].children = [local, { type: 'list', key: 'list', ordered: true, children: [
    { type: 'list_item', key: 'item', children: [snippet] },
  ] }]
  assert.deepEqual(blockDepths(body), new Map([['S', 3]]))
})

test('a display batch shares identical insertions but defers a different selection with the same key', () => {
  const first = { node: a }, duplicate = { node: structuredClone(a) }
  const replacement = { node: index(a.key, 'b') }, trial = { calculation: { key: 'out', source: '1' } }
  const pending = new Set([first, trial, replacement, duplicate])
  assert.deepEqual(nextBatch(pending), { batch: [first, duplicate], refs: [a], calculation: undefined })
  assert.equal(pending.size, 4)
  assert.deepEqual(nextBatch(new Set([trial, replacement])), { batch: [trial], refs: [], calculation: trial.calculation })
})

// Drive visibility, batching, deadlines and worker deliveries independently, including
// callbacks already queued at the time of unsubscribe, termination or replacement.
function setup(t: TestContext) {
  const timers = new Map<number, { fn: () => void; ms: number }>()
  let serial = 0
  const events: string[] = []
  const jobs: {
    request: ReferenceRequest
    reply: (data: object) => void
    error: () => void
    success: (results: Record<string, ReferenceResult>, versions?: Record<string, string>, evaluation?: Evaluation) => void
  }[] = []
  let show: (target: Element) => void
  const globals = {
    window: {
      setTimeout(fn: () => void, ms: number) { timers.set(++serial, { fn, ms }); return serial },
      clearTimeout(id: number) { timers.delete(id) },
      dispatchEvent(event: Event) { events.push(event.type) },
    },
    IntersectionObserver: class {
      constructor(callback: IntersectionObserverCallback) {
        show = target => callback([{ target, isIntersecting: true } as IntersectionObserverEntry], this as unknown as IntersectionObserver)
      }
      observe() {}
      unobserve() {}
      disconnect() {}
    },
    Worker: class {
      onmessage!: (event: { data: object }) => void
      onerror!: () => void
      postMessage(request: ReferenceRequest) {
        const receive = this.onmessage
        const reply = (data: object) => receive({ data: { id: request.id, ...data } })
        jobs.push({ request, reply, error: this.onerror, success(results, versions = {}, evaluation) {
          const dependencies = Object.fromEntries(request.refs.map(n => [n.key, Object.keys(versions)]))
          reply({ results, versions, dependencies, evaluation })
        } })
      }
      terminate() {}
    },
  }
  const client = new ReferenceClient(root, draft('出発'))
  t.after(() => client.dispose())
  for (const [key, value] of Object.entries(globals)) {
    const previous = Object.getOwnPropertyDescriptor(globalThis, key)
    Object.defineProperty(globalThis, key, { value, configurable: true })
    t.after(() => {
      if (previous) Object.defineProperty(globalThis, key, previous)
      else Reflect.deleteProperty(globalThis, key)
    })
  }
  function subscribe(node: ReferenceNode, hidden = false) {
    const log: Outcome[] = []
    const element = {} as Element
    const stop = client.subscribe(element, node, !hidden, value => log.push(value))
    return { log, stop, show: () => show(element) }
  }
  function tick(ms = 32) {
    for (const [id, timer] of [...timers]) {
      if (timer.ms === ms && timers.delete(id)) timer.fn()
    }
  }
  const sent = () => jobs.map(job => job.request.refs.map(n => n.key).join(''))
  return { client, subscribe, tick, jobs, sent, events }
}

test('draft outlines coalesce edits while external validation is stalled or rejected', t => {
  const { client, subscribe, tick, jobs, sent } = setup(t)
  const l = subscribe(local), explicit = subscribe(index('E', root)), remote = subscribe(a)
  tick()
  assert.deepEqual(sent().sort(), ['A', 'LE'])
  const external = jobs[sent().indexOf('A')]
  const initial = jobs[sent().indexOf('LE')]
  client.updateDraft(draft('出発時'))
  client.updateDraft(draft('出発時刻'))
  initial.success({ L: headings('出発'), E: headings('出発') })
  tick()
  assert.deepEqual(l.log, [])
  assert.equal(jobs[2].request.root?.body['doc-root'].heading.title, '出発時刻')
  jobs[2].success({ L: headings('出発時刻'), E: limit })
  client.updateDraft(draft('帰港'))
  tick()
  external.reply({ denied: ['a'] })
  external.reply({ status: 409 })
  jobs[3].success({ L: headings('帰港'), E: headings('帰港') })
  client.updateDraft(draft('到着'))
  tick()
  jobs[4].success({ L: headings('到着'), E: headings('到着') })
  assert.deepEqual(remote.log, [unavailable])
  assert.deepEqual(l.log, [headings('出発時刻'), headings('帰港'), headings('到着')])
  assert.deepEqual(explicit.log, [limit, headings('帰港'), headings('到着')])
  assert.deepEqual(sent().slice(2), ['LE', 'LE', 'LE'])
})

for (const status of [500, 0, 413, 'timeout', 'error'] as const) test(`failure ${status} leaves verified and unseen subscriptions alone`, t => {
  const { subscribe, tick, jobs, sent } = setup(t)
  const first = subscribe(a), later = subscribe(c, true)
  tick()
  jobs[0].success({ A: headings('A') }, { a: 'v1' })
  const failed = subscribe(b)
  tick()
  if (status === 'timeout') tick(30_000)
  else if (status === 'error') jobs[1].error()
  else jobs[1].reply({ status })
  assert.deepEqual(first.log, [headings('A')])
  assert.deepEqual(failed.log, [status === 413 ? limit : 'failed'])
  assert.deepEqual(later.log, [])
  later.show()
  tick()
  assert.deepEqual(sent(), ['A', 'B', 'C'])
  jobs[1].success({ B: headings('B') }, { b: 'late' })
  jobs[1].error()
  jobs[2].success({ C: headings('C') }, { c: 'ok' })
  assert.deepEqual(later.log, [headings('C')])
  assert.equal(failed.log.length, 1)
  reportSource('a')
  assert.deepEqual(first.log, [headings('A'), unavailable])
})

test('a failed obsolete insertion cannot consume the replacement or its second subscriber', t => {
  const { subscribe, tick, jobs, sent } = setup(t)
  const old = subscribe(a)
  tick()
  old.stop()
  const next = subscribe(index('A', 'b')), duplicate = subscribe(index('A', 'b'))
  jobs[0].reply({ status: 500 })
  tick()
  assert.deepEqual(sent(), ['A', 'A'])
  assert.deepEqual(jobs[1].request.refs, [index('A', 'b')])
  duplicate.stop()
  jobs[1].success({ A: headings('B') }, { b: 'v2' })
  assert.deepEqual([old.log, duplicate.log, next.log], [[], [], [headings('B')]])
})

test('only moving a block to another depth repeats its external check, even during its first request', t => {
  const { subscribe, tick, jobs, client, sent } = setup(t)
  const ref = subscribe(snippet)
  tick()
  client.updateDraft(draft('改題', true))
  jobs[0].success({ S: { blocks: [], title: '旧' } }, { a: '1' })
  tick()
  assert.deepEqual(sent(), ['S', 'S'])
  assert.ok(!ref.log.some(Boolean))
  jobs[1].success({ S: limit }, { a: '1' })
  client.updateDraft(draft('改題2', true))
  tick()
  assert.equal(jobs.length, 2)
  client.updateDraft(draft('改題2'))
  tick()
  assert.equal(ref.log.at(-1), undefined)
  jobs[2].success({ S: { blocks: [], title: '浅い' } }, { a: '1' })
  assert.deepEqual(ref.log.filter(Boolean), [limit, { blocks: [], title: '浅い' }])
})

test('a transient failure at the old position leaves the pending placement check intact', t => {
  const { subscribe, tick, jobs, client, sent } = setup(t)
  const ref = subscribe(snippet)
  tick()
  client.updateDraft(draft('改題', true))
  jobs[0].reply({ status: 500 })
  tick()
  assert.deepEqual(sent(), ['S', 'S'])
  assert.ok(!ref.log.some(Boolean))
  jobs[1].success({ S: limit }, { a: '1' })
  assert.deepEqual(ref.log.filter(Boolean), [limit])
})

test('a revoked path back into the draft cannot reappear after a delayed edit response', t => {
  const { subscribe, tick, jobs, client } = setup(t)
  const ref = subscribe(snippet)
  tick()
  const value = { blocks: [], usesRoot: true, title: 'A' }
  jobs[0].success({ S: value }, { a: '1', b: '2' })
  client.updateDraft(draft('改題'))
  tick()
  reportSource('b')
  jobs[1].success({ S: value }, { a: '1', b: '2' })
  client.updateDraft(draft('再改題'))
  tick()
  assert.deepEqual(ref.log, [value, undefined, unavailable])
  assert.equal(jobs.length, 2)
})

test('a combined check revokes prior displays and trials, and ignores cancelled calculations', t => {
  const { subscribe, tick, jobs, client } = setup(t)
  const first = subscribe(a)
  tick()
  jobs[0].success({ A: headings('A') }, { a: '1' })
  const trials: Evaluation[] = []
  const cancel = client.calculate({ key: 'result', source: '1' }, r => trials.push(r))
  tick()
  cancel()
  client.calculate({ key: 'result', source: '2' }, r => trials.push(r))
  jobs[1].success({}, { a: '1' }, { results: {} })
  jobs[2].success({}, { a: '1' }, evaluation)
  const second = subscribe(b)
  tick()
  jobs[3].reply({ denied: ['a', 'b'] })
  jobs[3].reply({ status: 409 })
  assert.deepEqual(first.log, [headings('A'), unavailable])
  assert.deepEqual(second.log, [unavailable])
  assert.deepEqual(trials, [evaluation, { failed: true }])
})

test('401 ends the session including pending local work, visibility waits and future submissions', t => {
  const { subscribe, tick, jobs, sent, events, client } = setup(t)
  const visible = subscribe(a), hidden = subscribe(b, true)
  tick()
  const l = subscribe(local)
  tick()
  jobs[0].reply({ status: 401 })
  jobs[1]?.success({ L: headings('late') })
  const count = sent().length
  hidden.show()
  subscribe(c)
  client.calculate({}, () => assert.fail())
  tick()
  assert.deepEqual([visible.log, hidden.log, l.log], [[unavailable], [unavailable], [unavailable]])
  assert.deepEqual(events, ['sousarc-session-expired'])
  assert.equal(sent().length, count)
})

test('the local path survives an empty outline and worker failure without admitting a root section retrieval', t => {
  const { subscribe, client, tick, jobs, sent } = setup(t)
  const outline = subscribe(local)
  const ref = subscribe({ type: 'block_reference', key: 'R', ref: {
    kind: 'retrieve', document: root, target: { kind: 'section', key: root },
  } })
  tick()
  assert.deepEqual(sent(), ['L', 'R'])
  assert.deepEqual(jobs.map(job => job.request.outline), [true, false])
  jobs[0].success({ L: { blocks: [], issue: 'empty' } })
  jobs[1].success({ R: headings('節') }, { a: 'v1' })
  client.updateDraft(draft('見出し'))
  tick()
  jobs[2].error()
  client.updateDraft(draft('次の見出し'))
  tick()
  jobs[3].success({ L: headings('次の見出し') })
  assert.deepEqual(outline.log, [{ blocks: [], issue: 'empty' }, 'failed', headings('次の見出し')])
  assert.deepEqual(ref.log, [headings('節')])
  assert.deepEqual(sent(), ['L', 'R', 'L', 'L'])
})

test('a timeout passes quota and checks to the queued request but never a stale response', t => {
  const { subscribe, tick, jobs, sent } = setup(t)
  const first = subscribe(a)
  tick()
  const usage = { keys: new Set(['a']), bytes: 45, versions: new Map([['a', '1']]) }
  jobs[0].reply({ usage })
  jobs[0].success({ A: headings('A') }, { a: '1' })
  subscribe(b)
  tick()
  const queued = subscribe(c)
  tick(30_000)
  assert.deepEqual(sent(), ['A', 'B', 'C'])
  assert.deepEqual(jobs[2].request.usage, usage)
  assert.ok(jobs[2].request.root)
  jobs[2].reply({ id: jobs[1].request.id, status: 401 })
  jobs[1].reply({ denied: ['a'] })
  jobs[2].success({ C: headings('C') }, { c: '1' })
  assert.deepEqual(first.log, [headings('A')])
  assert.deepEqual(queued.log, [headings('C')])
})

test('a trial conflict invalidates both the prior display and the trial without a fallback success', t => {
  const { subscribe, tick, jobs, client } = setup(t)
  const first = subscribe(a)
  tick()
  jobs[0].success({ A: headings('A') }, { a: '1' })
  const results: Evaluation[] = []
  client.calculate({ key: 'result', source: 'trial' }, r => results.push(r))
  tick()
  jobs[1].reply({ denied: ['a'] })
  jobs[1].reply({ status: 409 })
  jobs[1].success({}, { a: '1' }, evaluation)
  assert.deepEqual(first.log, [headings('A'), unavailable])
  assert.deepEqual(results, [{ failed: true }])
  assert.equal(jobs.length, 2)
})
