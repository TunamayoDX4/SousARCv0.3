import assert from 'node:assert/strict'
import { mock, test } from 'node:test'
import { documentMenu, readerHeadingAnchor, type MenuActions, type MenuTarget } from '../src/reader/documentMenu.ts'
import { emptySelection, selectedBranches, selectRow, singleSelectedRow } from '../src/reader/treeSelection.ts'
import type { Entry } from '../src/reader/types.ts'

const book: Entry = { key: 'book', parent: null, id: 'book', title: 'Book', kind: 'book', workshop: 'workshop', scope: null }
const page: Entry = { ...book, key: 'page', parent: book.key, id: 'page', title: 'Page', kind: 'page' }
const tag: Entry = { ...book, key: 'tag', parent: book.key, id: 'tag', title: 'Tag', kind: 'tag', scope: 'book' }
const entries = [book, page, tag]
const visible = entries.map(entry => entry.key)
const click = { ctrlKey: false, metaKey: false, shiftKey: false }
const outerAnchor = 'AAAAAAAAAAA'
const innerAnchor = 'BBBBBBBBBBA'

test('copy uses the single explicit row even when its descendants are highlighted', () => {
  const selection = selectRow(emptySelection, visible, book.key, click)
  const { effective, roots } = selectedBranches(entries, selection)
  assert.deepEqual([...effective], visible)
  assert.equal(singleSelectedRow(selection, visible), book.key)

  const withChild = selectRow(selection, visible, page.key, { ...click, ctrlKey: true })
  assert.deepEqual(selectedBranches(entries, withChild).roots, roots)
  assert.equal(singleSelectedRow(withChild, visible), null)
  assert.equal(singleSelectedRow(selectRow(selection, visible, page.key, { ...click, shiftKey: true }), visible), null)
})

test('copy uses only a visible selection in the current list', () => {
  const pickedPage = selectRow(emptySelection, visible, page.key, click)
  const pickedTag = selectRow(emptySelection, [tag.key], tag.key, click)
  assert.equal(singleSelectedRow(emptySelection, visible), null)
  assert.equal(singleSelectedRow(pickedPage, [book.key]), null)
  assert.equal(singleSelectedRow(pickedPage, [tag.key]), null)
  assert.equal(singleSelectedRow(pickedTag, [tag.key]), tag.key)
})

test('heading hits use the direct body section anchor, including nested headings with the same title', () => {
  for (const [anchor, expected] of [[outerAnchor, outerAnchor], [innerAnchor, innerAnchor], ['invalid', null], [null, null]]) {
    const heading = { textContent: '同じ見出し', parentElement: { getAttribute: mock.fn(() => anchor) } }
    const hit = { closest: mock.fn(() => heading) }
    assert.equal(readerHeadingAnchor(hit as unknown as Element), expected)
    assert.deepEqual(hit.closest.mock.calls[0].arguments,
      ['.reader-main article .reader-content .reader-section > :is(h1, h2, h3, h4, h5, h6).reader-heading'])
    assert.deepEqual(heading.parentElement.getAttribute.mock.calls[0].arguments, ['data-anchor'])
  }
  assert.equal(readerHeadingAnchor({ closest: () => null } as unknown as Element), null)
})

test('the heading action passes its anchor alongside the existing document link action', () => {
  const target: MenuTarget = { area: 'document', entry: page, sourceId: 1, workshop: null, book }
  const link = mock.fn<(anchor?: string) => void>()
  const noop = () => {}
  const actions: MenuActions = {
    permissions: null, navigate: noop, split: () => false, create: noop, link, clip: noop, remove: noop, transfer: noop, trash: noop,
  }
  const headingItems = documentMenu({ ...target, headingAnchor: innerAnchor }, actions)
  const documentLink = headingItems.find(item => item.kind === 'action' && item.id === 'reader.link')
  const headingLink = headingItems.find(item => item.kind === 'action' && item.id === 'reader.heading-link')
  assert.ok(documentLink?.kind === 'action' && headingLink?.kind === 'action')
  assert.equal(headingLink.label, '見出しへのリンクをコピー')
  documentLink.run()
  headingLink.run()
  assert.deepEqual(link.mock.calls.map(call => call.arguments), [[], [innerAnchor]])

  for (const outside of [target, { ...target, area: 'tree' as const, headingAnchor: innerAnchor }]) {
    assert.equal(documentMenu(outside, actions).some(item => item.kind === 'action' && item.id === 'reader.heading-link'), false)
  }
})
