import assert from 'node:assert/strict'
import test from 'node:test'
import { browseLinkCandidates, linkSearchInput, searchLinkCandidates } from '../src/editor/linkSearch.ts'
import { scopedCapabilities } from '../src/reader/searchSettings.ts'
import type { SearchCapabilities, SearchHit } from '../src/reader/searchTypes.ts'
import type { Entry, Tree } from '../src/reader/types.ts'

const available: SearchCapabilities = {
  methods: ['exact', 'prefix', 'partial', 'distance', 'regex', 'bm25', 'vector'],
  preprocess: ['whitespace'], dictionary: null,
}

test('standard link search uses all fields, the original weights, and the saved document as anchor', () => {
  assert.deepEqual(linkSearchInput('  場面  ', 'workshop', 'book', 'standard', ['page', 'tag'], 'editing', available), {
    query: '場面', workshop: 'workshop', book: 'book',
    methods: { exact: 1, prefix: 0.5, partial: 0.25 },
    fields: ['title', 'id', 'summary', 'overview', 'heading', 'body', 'table'], kinds: ['page', 'tag'],
    preprocess: 'whitespace', sort: 'relevance', explain: false, context: { anchor_page: 'editing' }, limit: 50,
  })
})

test('single-method searches use only that method and honor scope capabilities', () => {
  const pattern = linkSearchInput('第[0-9]+ 章', 'workshop', undefined, 'regex', ['page'], undefined, available)
  assert.deepEqual(pattern.condition, { term: '第[0-9]+ 章' })
  assert.equal(pattern.query, undefined)
  const bm25 = linkSearchInput('本文', 'workshop', undefined, 'bm25', ['page'], undefined, available)
  assert.deepEqual(bm25.methods, { bm25: 1 })
  assert.equal(bm25.book, undefined)
  assert.equal(bm25.context, undefined)
  const global = scopedCapabilities(available, true)
  const partial = linkSearchInput('本文', null, undefined, 'partial', ['page'], 'editing', global)
  assert.deepEqual(partial.methods, { partial: 1 })
  assert.equal(partial.workshop, undefined)
  assert.throws(() => linkSearchInput('本文', null, undefined, 'bm25', ['page'], undefined, global), /検索方式/)
  assert.throws(() => linkSearchInput('本文', null, undefined, 'standard', [], undefined, global), /文書の種類/)
})

function entry(key: string, kind: Entry['kind'], parent: string | null): Entry {
  return { key, kind, id: key, title: key, parent, workshop: 'workshop', scope: kind === 'tag' ? 'book' : null }
}

test('blank-query browsing keeps tree order and visits pages beneath filtered-out books', () => {
  const book = entry('book', 'book', null)
  const firstPage = entry('first-page', 'page', book.key)
  const childPage = entry('child-page', 'page', firstPage.key)
  const secondPage = entry('second-page', 'page', book.key)
  const tag = entry('local-tag', 'tag', book.key)
  const otherBook = entry('other-book', 'book', null)
  const otherPage = entry('other-page', 'page', otherBook.key)
  const tree: Tree = {
    workshop: { key: 'workshop', id: 'shop', title: 'WorkShop' },
    entries: [book, tag, firstPage, secondPage, childPage, otherBook, otherPage],
  }
  assert.deepEqual(browseLinkCandidates(tree, ['book', 'page', 'tag']).map(row => row.entry),
    [book, firstPage, childPage, secondPage, tag, otherBook, otherPage])
  assert.deepEqual(browseLinkCandidates(tree, ['page'], book), [
    { entry: firstPage, depth: 1 }, { entry: childPage, depth: 2 }, { entry: secondPage, depth: 1 },
  ])
})

test('ranked candidates preserve the first excerpt per document and cap the distinct list at 50', () => {
  const shared = entry('shared', 'page', 'book')
  const hit = (entry: Entry, snippet: string, score = 1): SearchHit => ({ entry, field: 'body', anchor: null, snippet, score })
  const hits = [
    hit(shared, '最初の抜粋', 3), hit(shared, '別の抜粋', 2),
    ...Array.from({ length: 51 }, (_, index) => hit(entry('page-' + index, 'page', 'book'), '本文')),
  ]
  const rows = searchLinkCandidates(hits)
  assert.equal(rows.length, 50)
  assert.deepEqual(rows[0], { entry: shared, depth: 0, snippet: '最初の抜粋' })
  assert.equal(rows.at(-1)?.entry.key, 'page-48')
})
