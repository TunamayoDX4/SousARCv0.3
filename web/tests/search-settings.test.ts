import assert from 'node:assert/strict'
import { test } from 'node:test'
import { parseSearchExpression } from '../src/reader/searchExpression.ts'
import { initialDraft, scopedCapabilities, scopedSettings, searchInput, validDraft, validSearch } from '../src/reader/searchSettings.ts'

test('boolean search retains literal words, negation, nesting and precedence', () => {
  assert.deepEqual(parseSearchExpression('("森 OR 湖" OR 山) AND NOT 廃止 "AND"'), {
    and: [{ or: [{ term: '森 OR 湖' }, { term: '山' }] }, { not: { term: '廃止' } }, { term: 'AND' }],
  })
  assert.deepEqual(parseSearchExpression('a b OR c'), { or: [{ and: [{ term: 'a' }, { term: 'b' }] }, { term: 'c' }] })
  for (const broken of ['a OR', '(a', 'a)', 'a AND OR b', '""', '"unclosed', 'NOT '.repeat(40) + 'x']) {
    assert.throws(() => parseSearchExpression(broken), broken)
  }
})

test('requests only use supported methods and preprocessors for the chosen scope', () => {
  const all = scopedCapabilities({ methods: ['exact', 'regex', 'vector'], preprocess: ['whitespace', 'lindera'],
    dictionary: { name: 'ipadic', fingerprint: 'd' } }, true)
  const draft = initialDraft(null, true)
  const settings = scopedSettings({ ...draft.settings, methods: { exact: 2, regex: 3 }, preprocess: 'lindera' }, all)
  const request = searchInput({ query: ' 川 OR "retired" ', workshop: null, settings: { ...settings, boolean: true } })
  assert.deepEqual(request.methods, { exact: 2 })
  assert.equal(request.preprocess, 'whitespace')
  assert.deepEqual(request.condition, { or: [{ term: '川' }, { term: 'retired' }] })
  assert.equal(request.query, undefined)
  assert.equal(request.workshop, undefined)
  assert.equal(request.book, undefined)
  assert.deepEqual(scopedCapabilities({ ...all, preprocess: ['lines', 'lindera'], dictionary: null }, false).preprocess, ['lines'])
})

test('drafts preserve in-progress edits while executed searches require valid inputs', () => {
  const settings = initialDraft(null, true).settings
  const search = { query: '海', workshop: 'w', book: 'b', settings, context: { anchor_page: 'p', active_documents: ['a'] } }
  assert.deepEqual(searchInput(search).context, search.context)
  assert.equal(validSearch(search), true)
  assert.equal(validSearch({ ...search, context: { active_documents: 1 } }), false)
  assert.equal(validSearch({ query: 'old', workshop: null }), true)
  for (const invalid of [{ methods: {} }, { methods: { regex: 101 } }, { fields: [] }, { kinds: [] }]) {
    const incomplete = { ...settings, ...invalid }
    assert.equal(validDraft({ query: '', settings: incomplete, scope: 'book' }), true)
    assert.equal(validSearch({ ...search, settings: incomplete }), false)
  }
})

test('table search is available by default and earlier saved field selections remain valid', () => {
  const draft = initialDraft(null, true)
  assert.ok(draft.settings.fields.includes('table'))
  const oldSettings = { ...draft.settings, fields: draft.settings.fields.filter(field => field !== 'table') }
  const saved = { query: '月影', workshop: 'w', settings: oldSettings }
  assert.equal(validSearch(saved), true)
  assert.equal(validDraft({ ...draft, settings: oldSettings }), true)
  assert.deepEqual(initialDraft(saved, true).settings.fields, oldSettings.fields)
  assert.deepEqual(searchInput(saved).fields, oldSettings.fields)

  const search = { ...saved, query: '月影 AND NOT 廃止', settings: { ...oldSettings, fields: draft.settings.fields.filter(field => field === 'table'), boolean: true } }
  assert.equal(validSearch(search), true)
  assert.deepEqual(searchInput(search).fields, ['table'])
  assert.deepEqual(searchInput(search).condition, { and: [{ term: '月影' }, { not: { term: '廃止' } }] })
})

test('reference expansion is opt-in and survives restoring a detailed search', () => {
  const draft = initialDraft(null, true)
  const search = { query: '青葉', workshop: 'w', book: 'b', settings: draft.settings }
  assert.ok(!('resolution' in searchInput(search)))
  const expanded = { ...search, settings: { ...search.settings, resolution: 'resolved' as const } }
  assert.equal(validSearch(expanded), true)
  const restored = initialDraft(expanded, true)
  assert.equal(validDraft(restored), true)
  assert.equal(searchInput({ ...search, settings: restored.settings }).resolution, 'resolved')
  assert.ok(!('resolution' in searchInput({ ...search, settings: { ...restored.settings, resolution: 'source' } })))
  assert.equal(validSearch({ ...search, settings: { ...search.settings, resolution: true } }), false)
})
