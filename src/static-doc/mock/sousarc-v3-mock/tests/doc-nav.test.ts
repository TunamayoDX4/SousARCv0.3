import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { test } from 'node:test'
import type { TestContext } from 'node:test'
import { loadWorkshop } from '../src/app/documents/loadWorkshop.ts'
import { createDocumentTree } from '../src/app/doc-nav/tree.ts'
import { createDocumentIndex, documentKey } from '../src/app/documents/targets.ts'
import type { BookDocument, WorkshopInfo } from '../src/app/documents/types.ts'

const workshop: WorkshopInfo = JSON.parse(await readFile(
  new URL('../src/assets/workshops/sousarc/workshop-info.json', import.meta.url), 'utf8',
))
const book: BookDocument = JSON.parse(await readFile(
  new URL('../src/assets/workshops/sousarc/books/sprite-ideas.json', import.meta.url), 'utf8',
))
const assetUrls = {
  'workshop-info.json': '/mock/workshop-info.json',
  'books/sprite-ideas.json': '/mock/sprite-ideas.json',
}

function mockFiles(t: TestContext, files: Record<string, unknown>) {
  return t.mock.method(globalThis, 'fetch', async (url) => {
    const path = String(url)
    return Object.hasOwn(files, path)
      ? Response.json(files[path])
      : new Response(null, { status: 404 })
  })
}

function anotherBook(): BookDocument {
  const second = structuredClone(book)
  second.book_uuid = 'another-book-uuid'
  second.book_id = 'another-book'
  function rename(pages: BookDocument['child_pages']) {
    for (const page of pages) {
      page.page_uuid += '-second'
      rename(page.child_pages)
    }
  }
  rename(second.child_pages)
  return second
}

test('the fixture reproduces the eight documents, hierarchy, and automatic counts', () => {
  const { rows, maxDepth } = createDocumentTree([book])
  assert.deepEqual(rows.map((row) => [row.id, row.depth, row.count]), [
    ['sprites-ideas', 0, '2/7(8)'],
    ['sprites-life', 1, '1/2'],
    ['sprites-childcare', 2, '0/1'],
    ['sprites-culture', 1, '3/4'],
    ['sprites-education', 2, '0/1'],
    ['sprites-technology', 2, '0/1'],
    ['sprites-money', 2, '0/1'],
    ['sprites-setting', 1, undefined],
  ])
  assert.deepEqual(rows.map((row) => row.rowSpan), [16, 4, 2, 8, 2, 2, 2, 2])
  assert.deepEqual(rows.map((row) => row.hasChildren), [true, true, false, true, false, false, false, false])
  assert.equal(maxDepth, 2)
  assert.equal(new Set(rows.map((row) => row.key)).size, 8)
})

test('added depth and another book update counts and table dimensions', () => {
  const expanded = structuredClone(book)
  expanded.child_pages[0].child_pages[0].child_pages.push({
    page_title: '巣作り',
    page_id: 'sprites-nesting',
    page_uuid: '01a1cdde-1b0b-70d1-a2b3-000000000001',
    child_pages: [],
  })
  const emptyBook: BookDocument = {
    ...book,
    book_id: 'another-book',
    book_uuid: '01a1cdde-1b0b-70d1-a2b3-000000000002',
    child_pages: [],
  }
  const { rows, maxDepth } = createDocumentTree([expanded, emptyBook])
  assert.equal(maxDepth, 3)
  assert.equal(rows[0].count, '2/8(9)')
  assert.equal(rows[0].rowSpan, 18)
  assert.equal(rows[1].count, '1/3')
  assert.equal(rows[2].count, '1/2')
  assert.equal(rows[3].depth, 3)
  assert.equal(rows[9].count, '0/1(2)')
  assert.equal(rows[9].rowSpan, 4)
  assert.equal(new Set(rows.map((row) => row.key)).size, rows.length)
  assert.ok(rows.every((row) => maxDepth - row.depth + 1 >= 1))
})

test('collapsing a page hides its descendants and shrinks ancestor spans without changing counts', () => {
  const { rows, maxDepth } = createDocumentTree([book], new Set([
    `page:${book.child_pages[1].page_uuid}`,
  ]))
  assert.deepEqual(rows.map((row) => row.id), [
    'sprites-ideas', 'sprites-life', 'sprites-childcare', 'sprites-culture', 'sprites-setting',
  ])
  assert.deepEqual(rows.map((row) => row.rowSpan), [10, 4, 2, 2, 2])
  assert.equal(rows[0].count, '2/7(8)')
  assert.equal(rows[3].count, '3/4')
  assert.equal(maxDepth, 2)
})

test('collapsing a book hides both pages and tags without affecting another book', () => {
  const secondBook = anotherBook()
  const { rows, maxDepth } = createDocumentTree([book, secondBook], new Set([
    `book:${book.book_uuid}`,
  ]))
  assert.equal(rows[0].id, 'sprites-ideas')
  assert.equal(rows[0].rowSpan, 2)
  assert.equal(rows[0].count, '2/7(8)')
  assert.equal(rows[1].id, 'another-book')
  assert.equal(rows[1].rowSpan, 16)
  assert.equal(rows.length, 9)
  assert.equal(maxDepth, 2)
})

test('reopening a book preserves collapsed child pages and reopening the child restores its descendants', () => {
  const bookKey = `book:${book.book_uuid}`
  const pageKey = `page:${book.child_pages[1].page_uuid}`
  const collapsedKeys = new Set([bookKey, pageKey])
  assert.equal(createDocumentTree([book], collapsedKeys).rows.length, 1)
  assert.equal(createDocumentTree([book], collapsedKeys).maxDepth, 2)

  collapsedKeys.delete(bookKey)
  assert.equal(createDocumentTree([book], collapsedKeys).rows.length, 5)
  collapsedKeys.delete(pageKey)
  assert.deepEqual(createDocumentTree([book], collapsedKeys), createDocumentTree([book]))
})

test('empty books and leaves have no toggle, while a book with only tags can collapse', () => {
  const emptyBook = { ...book, child_pages: [], 'book-tags': [] }
  assert.equal(createDocumentTree([emptyBook]).rows[0].hasChildren, false)

  const tagsOnly = { ...book, child_pages: [] }
  const expanded = createDocumentTree([tagsOnly])
  assert.deepEqual(expanded.rows.map((row) => row.hasChildren), [true, false])
  const collapsed = createDocumentTree([tagsOnly], new Set([`book:${book.book_uuid}`]))
  assert.equal(collapsed.rows.length, 1)
  assert.equal(collapsed.rows[0].rowSpan, 2)
  assert.equal(collapsed.rows[0].count, expanded.rows[0].count)
  assert.equal(collapsed.maxDepth, expanded.maxDepth)
})

test('an empty workshop has no document rows', () => {
  assert.deepEqual(createDocumentTree([]), { rows: [], maxDepth: 0 })
})

test('loading follows explicit asset references with cache bypass and a shared abort signal', async (t) => {
  const fetchMock = mockFiles(t, {
    '/mock/workshop-info.json': workshop,
    '/mock/sprite-ideas.json': book,
  })
  const controller = new AbortController()
  assert.deepEqual(await loadWorkshop(assetUrls, controller.signal), { workshop, books: [book] })
  assert.deepEqual(fetchMock.mock.calls.map((call) => call.arguments), [
    ['/mock/workshop-info.json', { cache: 'no-store', signal: controller.signal }],
    ['/mock/sprite-ideas.json', { cache: 'no-store', signal: controller.signal }],
  ])
})

test('an empty book list is valid and does not request a book', async (t) => {
  const fetchMock = mockFiles(t, { '/mock/workshop-info.json': { ...workshop, books: [] } })
  const result = await loadWorkshop(assetUrls)
  assert.deepEqual(result.books, [])
  assert.equal(fetchMock.mock.callCount(), 1)
})

test('books retain manifest order even when a later request finishes first', async (t) => {
  const first = Promise.withResolvers<Response>()
  const secondRequested = Promise.withResolvers<void>()
  const secondBook = { ...anotherBook(), book_id: 'second-book' }
  t.mock.method(globalThis, 'fetch', async (url) => {
    if (url === '/mock/workshop-info.json') {
      return Response.json({ ...workshop, books: ['books/first.json', 'books/second.json'] })
    }
    if (url === '/mock/first.json') return first.promise
    secondRequested.resolve()
    return Response.json(secondBook)
  })
  const loading = loadWorkshop({
    'workshop-info.json': '/mock/workshop-info.json',
    'books/first.json': '/mock/first.json',
    'books/second.json': '/mock/second.json',
  })
  await secondRequested.promise
  first.resolve(Response.json(book))
  assert.deepEqual((await loading).books.map((item) => item.book_id), ['sprites-ideas', 'second-book'])
})

test('a missing manifest or referenced asset is reported before fetching that asset', async (t) => {
  const fetchMock = mockFiles(t, { '/mock/workshop-info.json': workshop })
  await assert.rejects(loadWorkshop({}), /参照先「workshop-info.json」/)
  assert.equal(fetchMock.mock.callCount(), 0)
  await assert.rejects(loadWorkshop({ 'workshop-info.json': '/mock/workshop-info.json' }), /参照先「books\/sprite-ideas.json」/)
  assert.equal(fetchMock.mock.callCount(), 1)
})

test('HTTP failures identify the document and status', async (t) => {
  mockFiles(t, { '/mock/workshop-info.json': workshop })
  await assert.rejects(loadWorkshop(assetUrls), /sprite-ideas.json.*HTTP 404/)
})

test('network failures identify the requested document', async (t) => {
  t.mock.method(globalThis, 'fetch', async () => { throw new TypeError('Failed to fetch') })
  await assert.rejects(loadWorkshop(assetUrls), /workshop-info.json.*取得できませんでした/)
})

test('invalid JSON is reported with its source', async (t) => {
  t.mock.method(globalThis, 'fetch', async () => new Response('{'))
  await assert.rejects(loadWorkshop(assetUrls), /workshop-info.json.*JSON形式/)
})

test('required fields are validated down to nested pages and tags', async (t) => {
  const broken = structuredClone(book)
  const files: Record<string, unknown> = {
    '/mock/workshop-info.json': workshop,
    '/mock/sprite-ideas.json': broken,
  }
  mockFiles(t, files)
  broken.child_pages[0].child_pages[0].page_title = ''
  await assert.rejects(loadWorkshop(assetUrls), /child_pages\[0\].child_pages\[0\]: page_title/)
  broken.child_pages[0].child_pages[0].page_title = '子育て'
  broken['book-tags'][0].tag_id = ''
  await assert.rejects(loadWorkshop(assetUrls), /book-tags\[0\]: tag_id/)
  files['/mock/workshop-info.json'] = { ...workshop, books: null }
  await assert.rejects(loadWorkshop(assetUrls), /books.*配列/)
})

test('a new load retries all documents and reflects changed JSON after a failure', async (t) => {
  const files: Record<string, unknown> = { '/mock/workshop-info.json': workshop }
  const fetchMock = mockFiles(t, files)
  await assert.rejects(loadWorkshop(assetUrls), /HTTP 404/)
  files['/mock/sprite-ideas.json'] = { ...book, book_title: '更新された設定' }
  assert.equal((await loadWorkshop(assetUrls)).books[0].book_title, '更新された設定')
  assert.equal(fetchMock.mock.callCount(), 4)
})

test('an aborted request keeps its abort error for the caller to discard', async (t) => {
  t.mock.method(globalThis, 'fetch', async (_url, options) => {
    options?.signal?.throwIfAborted()
    return Response.json(workshop)
  })
  const controller = new AbortController()
  controller.abort()
  await assert.rejects(loadWorkshop(assetUrls, controller.signal), { name: 'AbortError' })
})

test('body paths are optional for older metadata and validated when present', async (t) => {
  const legacy = structuredClone(book)
  delete legacy.body_path
  delete legacy.child_pages[0].body_path
  const files = { '/mock/workshop-info.json': workshop, '/mock/sprite-ideas.json': legacy }
  mockFiles(t, files)
  assert.equal((await loadWorkshop(assetUrls)).books[0].body_path, undefined)
  assert.equal(createDocumentTree([legacy]).rows[1].bodyPath, undefined)
  legacy.child_pages[0].body_path = ''
  await assert.rejects(loadWorkshop(assetUrls), /child_pages\[0\]: body_path/)
})

test('the document index includes every book and page without presentation data or tags', () => {
  const legacy = structuredClone(book)
  delete legacy.child_pages[0].body_path
  const { targets, byKey } = createDocumentIndex([legacy])
  const rows = createDocumentTree([legacy]).rows.filter((row) => row.kind !== 'tag')
  assert.equal(targets.length, 7)
  assert.deepEqual(targets.map((target) => target.key), rows.map((row) => row.key))
  assert.deepEqual(targets.map((target) => target.bodyPath), rows.map((row) => row.bodyPath))
  assert.ok(targets.every((target) => !('rowSpan' in target) && !('depth' in target)))
  assert.equal(byKey.get(documentKey('page', legacy.child_pages[0].page_uuid)), targets[1])
  assert.deepEqual(createDocumentIndex([]), { targets: [], byKey: new Map() })
})

test('duplicate book identities report both source files and manifest positions', async (t) => {
  const second = anotherBook()
  second.book_uuid = book.book_uuid
  mockFiles(t, {
    '/mock/workshop-info.json': { ...workshop, books: ['books/sprite-ideas.json', 'books/second.json'] },
    '/mock/sprite-ideas.json': book, '/mock/second.json': second,
  })
  await assert.rejects(loadWorkshop({ ...assetUrls, 'books/second.json': '/mock/second.json' }), (error: Error) => {
    assert.match(error.message, /生成キー.*重複/)
    assert.match(error.message, /books\[0\].*books\/sprite-ideas.json: book_uuid/)
    assert.match(error.message, /books\[1\].*books\/second.json: book_uuid/)
    return true
  })
})

test('repeated manifest references report their separate positions', async (t) => {
  mockFiles(t, {
    '/mock/workshop-info.json': { ...workshop, books: [...workshop.books, ...workshop.books] },
    '/mock/sprite-ideas.json': book,
  })
  await assert.rejects(loadWorkshop(assetUrls), /books\[1\].*book_uuid.*books\[0\].*book_uuid/)
})

test('duplicate page identities are rejected in deep siblings and across books', async (t) => {
  const first = structuredClone(book)
  const second = anotherBook()
  const files: Record<string, unknown> = {
    '/mock/workshop-info.json': workshop, '/mock/sprite-ideas.json': first,
    '/mock/second.json': second,
  }
  mockFiles(t, files)
  first.child_pages[1].child_pages[2].page_uuid = first.child_pages[0].child_pages[0].page_uuid
  await assert.rejects(loadWorkshop(assetUrls), /child_pages\[1\].child_pages\[2\]: page_uuid.*child_pages\[0\].child_pages\[0\]: page_uuid/)
  first.child_pages[1].child_pages[2].page_uuid = book.child_pages[1].child_pages[2].page_uuid
  second.child_pages[0].child_pages[0].page_uuid = first.child_pages[0].child_pages[0].page_uuid
  files['/mock/workshop-info.json'] = { ...workshop, books: [...workshop.books, 'books/second.json'] }
  await assert.rejects(loadWorkshop({ ...assetUrls, 'books/second.json': '/mock/second.json' }), /books\/second.json.child_pages\[0\].child_pages\[0\]: page_uuid.*books\/sprite-ideas.json/)
})

test('duplicate tags are rejected within a book', async (t) => {
  const duplicate = structuredClone(book)
  duplicate['book-tags'].push({ ...duplicate['book-tags'][0] })
  mockFiles(t, { '/mock/workshop-info.json': workshop, '/mock/sprite-ideas.json': duplicate })
  await assert.rejects(loadWorkshop(assetUrls), /book-tags\[1\]: tag_id.*book-tags\[0\]: tag_id/)
})

test('generated keys also reject collisions between kinds and ambiguous tag concatenations', async (t) => {
  const first = { ...book, book_uuid: 'book:root', child_pages: [] }
  const second = { ...anotherBook(), book_uuid: `root:tag:${first['book-tags'][0].tag_id}`, child_pages: [] }
  const files = {
    '/mock/workshop-info.json': { ...workshop, books: [...workshop.books, 'books/second.json'] },
    '/mock/sprite-ideas.json': first, '/mock/second.json': second,
  }
  mockFiles(t, files)
  const urls = { ...assetUrls, 'books/second.json': '/mock/second.json' }
  await assert.rejects(loadWorkshop(urls), /book_uuid.*book-tags\[0\]: tag_id/)
  first.book_uuid = 'page:root'
  second.book_uuid = 'second'
  second.child_pages = [{ page_uuid: `root:tag:${first['book-tags'][0].tag_id}`, page_id: 'page', page_title: 'ページ', child_pages: [] }]
  await assert.rejects(loadWorkshop(urls), /page_uuid.*book-tags\[0\]: tag_id/)
  second.child_pages = []
  first.book_uuid = 'root'
  first['book-tags'] = [{ tag_id: 'a:tag:b', tag_title: 'タグ1' }]
  second.book_uuid = 'root:tag:a'
  second['book-tags'] = [{ tag_id: 'b', tag_title: 'タグ2' }]
  await assert.rejects(loadWorkshop(urls), /books\/second.json.book-tags\[0\]: tag_id.*books\/sprite-ideas.json.book-tags\[0\]: tag_id/)
})

test('book/page UUID overlap, tags in different books, shared body paths and arbitrary UUID strings remain valid', async (t) => {
  const first = structuredClone(book)
  const second = anotherBook()
  first.book_uuid = '任意の識別子:1'
  first.child_pages[0].page_uuid = first.book_uuid
  second.body_path = first.body_path
  assert.equal(second['book-tags'][0].tag_id, first['book-tags'][0].tag_id)
  mockFiles(t, {
    '/mock/workshop-info.json': { ...workshop, books: [...workshop.books, 'books/second.json'] },
    '/mock/sprite-ideas.json': first, '/mock/second.json': second,
  })
  const result = await loadWorkshop({ ...assetUrls, 'books/second.json': '/mock/second.json' })
  assert.equal(result.books.length, 2)
  assert.equal(createDocumentIndex(result.books).targets.length, 14)
})
