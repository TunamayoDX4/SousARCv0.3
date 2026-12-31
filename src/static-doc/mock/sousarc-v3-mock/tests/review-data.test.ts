import assert from 'node:assert/strict'
import { readFile, readdir } from 'node:fs/promises'
import test from 'node:test'
import { parseReviewCorpus } from '../src/review/schema.ts'
import { countKinds, entriesOf, filterEntries } from '../src/review/model.ts'

const directory = new URL('../../../../../doc/review/', import.meta.url)
const files = (await readdir(directory)).filter((file) => file.endsWith('.json')).sort()
const canonical = await Promise.all(files.map(async (file) => JSON.parse(await readFile(new URL(file, directory), 'utf8'))))

test('canonical review JSON satisfies the shared schema, global IDs and local source references', () => {
  const corpus = parseReviewCorpus(canonical)
  assert.equal(corpus.length, 3)
  assert.deepEqual(corpus.map((review) => review.feature.id).sort(), ['document-editing', 'gui-ownership', 'platform-api'])
  const entries = entriesOf(corpus)
  assert.ok(entries.length > 0)
  assert.equal(Object.values(countKinds(entries)).reduce((sum, value) => sum + value, 0), entries.length)
  for (const entry of entries) {
    assert.ok(entry.sources.every((source) => entry.finding.sourceIds.includes(source.id)))
    assert.equal(entry.sources.length, entry.finding.sourceIds.length)
  }
  function checkPlaceholders(value: unknown) {
    if (typeof value === 'string') assert.doesNotMatch(value.trim(), /^(?:TODO|TBD|dummy|ダミー|未記入)$/i)
    else if (value && typeof value === 'object') Object.values(value).forEach(checkPlaceholders)
  }
  checkPlaceholders(corpus)
})

test('invalid review data fails with an actionable path before rendering', () => {
  const cases: [string, (data: typeof canonical) => void, RegExp][] = [
    ['version', (data) => { data[0].schemaVersion = 2 }, /schemaVersion/],
    ['duplicate source', (data) => { data[0].sources.push(data[0].sources[0]) }, /重複/],
    ['duplicate finding', (data) => { data[0].findings.push(data[0].findings[0]) }, /重複/],
    ['wrong prefix', (data) => { data[0].findings[0].id = 'other-feature-finding' }, /始めて/],
    ['cross-file source', (data) => { data[0].findings[0].sourceIds = [data[1].sources[0].id] }, /同じファイルに指定の出典/],
    ['empty evidence', (data) => { data[0].findings[0].sourceIds = [] }, /sourceIds/],
    ['missing source location', (data) => {
      data[0].sources[0].kind = 'code'
      delete data[0].sources[0].location
    }, /location/],
    ['missing source heading', (data) => {
      data[0].sources[0].kind = 'sousarc'
      data[0].sources[0].itemId = 'test-page'
      delete data[0].sources[0].heading
    }, /heading/],
    ['missing official URL', (data) => {
      data[0].sources[0].kind = 'official'
      delete data[0].sources[0].url
    }, /url/],
    ['missing guide heading', (data) => {
      data[0].sources[0].kind = 'guide'
      delete data[0].sources[0].heading
    }, /heading/],
    ['unsafe URL', (data) => { data[0].sources[0].url = 'javascript:alert(1)' }, /url/],
    ['invalid date', (data) => { data[0].checkedAt = 'yesterday' }, /checkedAt/],
    ['wrong kind', (data) => { data[0].findings[0].kind = 'unimplemented' }, /kind/],
    ['empty research method', (data) => { data[0].findings[0].aiResearch[0].method = '  ' }, /method/],
    ['empty human decision', (data) => { data[0].findings[0].decisionNeeded = '' }, /decisionNeeded/],
  ]
  for (const [name, mutate, error] of cases) {
    const data = structuredClone(canonical)
    mutate(data)
    assert.throws(() => parseReviewCorpus(data), error, name)
  }
})

test('substring search covers Japanese, evidence and AI research and intersects feature and kind', () => {
  const corpus = parseReviewCorpus(canonical)
  const entries = entriesOf(corpus)
  const gui = entries.find((entry) => entry.review.feature.id === 'gui-ownership')!
  const original = gui.sources.find((source) => source.kind === 'sousarc')!
  const base = { featureId: '', kind: '', query: '' }
  const snapshot = JSON.stringify(corpus)
  assert.equal(filterEntries(entries, base).length, entries.length)
  assert.ok(filterEntries(entries, { ...base, featureId: 'document-editing', query: '下書き' }).length > 0)
  for (const query of [gui.finding.title, original.itemId!, original.heading!, gui.finding.aiResearch[0].method,
    gui.finding.aiResearch[0].deliverable, gui.finding.aiResearch[0].humanDecision, gui.finding.decisionNeeded]) {
    assert.ok(filterEntries(entries, { ...base, query }).includes(gui), query)
  }
  assert.deepEqual(filterEntries(entries, { featureId: 'gui-ownership', kind: gui.finding.kind, query: gui.finding.title }), [gui])
  assert.deepEqual(filterEntries(entries, { featureId: 'platform-api', kind: gui.finding.kind, query: gui.finding.title }), [])
  assert.ok(filterEntries(entries, { ...base, query: 'tag' }).length > 0)
  assert.equal(filterEntries(entries, { ...base, query: 'TAG' }).length, filterEntries(entries, { ...base, query: 'tag' }).length)
  assert.deepEqual(filterEntries(entries, { ...base, query: 'この語句は正本に存在しません012345' }), [])
  assert.equal(JSON.stringify(corpus), snapshot)
})
