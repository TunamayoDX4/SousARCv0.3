import assert from 'node:assert/strict'
import { test } from 'node:test'
import { GapCursor } from 'prosemirror-gapcursor'
import { history, redoDepth, undoDepth } from 'prosemirror-history'
import type { Node as PMNode } from 'prosemirror-model'
import { EditorState, TextSelection, type Selection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { blockCursorPlugin } from '../src/editor/blockCursor.ts'
import { afterBlock, blockEndFallback, listParagraphCursor } from '../src/editor/blockPosition.ts'
import { schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'

const n = schema.nodes
const p = (...children: PMNode[]) => n.paragraph.create(null, children)
const item = (...blocks: PMNode[]) => n.list_item.create(null, blocks)

// Paragraphs before the target and outside its parent must stay out of reach.
function boundary(block: PMNode, ...following: PMNode[]) {
  const heading = n.root_heading.create()
  const before = p(schema.text('前'))
  const quote = n.quote.create(null, [before, block, ...following])
  const doc = n.doc.create(null, n.root_section.create(null, [heading, quote, p(schema.text('外'))]))
  doc.check()
  const start = 1 + heading.nodeSize + 1 + before.nodeSize
  const end = start + block.nodeSize
  const selection = afterBlock(doc, end)
  if (selection) {
    const state = EditorState.create({ doc, plugins: [history()] })
    const moved = state.apply(state.tr.setSelection(selection))
    assert.equal(moved.doc, doc)
    assert.equal(undoDepth(moved), 0)
    assert.equal(redoDepth(moved), 0)
  }
  return { start: doc.resolve(start), end: doc.resolve(end), selection }
}

function assertCaret(selection: Selection | null, paragraph: PMNode, offset: number) {
  assert.ok(selection instanceof TextSelection && selection.empty)
  assert.equal(selection.$head.parent, paragraph)
  assert.equal(selection.$head.parentOffset, offset)
}

test('block end settings are independent of the standard two-sided gap cursor flags', () => {
  for (const type of [n.root_heading, n.heading, n.root_section, n.section, n.quote, n.table, n.code_block, n.horizontal_rule]) {
    assert.deepEqual(type.spec.blockEndCursor, { enabled: true }, type.name)
  }
  for (const type of [n.paragraph, n.bullet_list, n.ordered_list]) {
    assert.equal(type.spec.createGapCursor, true)
    assert.equal(blockEndFallback(type.create()), type === n.paragraph ? 'textEnd' : 'lastParagraphEnd')
  }
  assert.equal(blockEndFallback(n.horizontal_rule.create()), null)
  assert.equal(blockEndFallback(null), null)
})

test('paragraphs keep the caret after all inline content, even with a following paragraph', () => {
  for (const paragraph of [p(), p(schema.text('本文')), p(n.hard_break.create()), p(schema.text('a'), n.empty_inline.create())]) {
    assertCaret(boundary(paragraph).selection, paragraph, paragraph.content.size)
    assertCaret(boundary(paragraph, p()).selection, paragraph, paragraph.content.size)
  }
})

function nonParagraphs() {
  const cell = n.table_cell.create(null, p(schema.text('セル')))
  const table = n.table.create(null, [
    n.caption.create(null, schema.text('表題')), n.table_body.create(null, n.table_row.create(null, cell)),
  ])
  const section = n.section.create(null, n.heading.create(null, schema.text('見出し')))
  return [section, table, n.code_block.create(null, schema.text('code')), n.horizontal_rule.create()]
}

test('list cursors find nested body paragraphs across mixed items and prefer them to a following paragraph', () => {
  for (const type of [n.bullet_list, n.ordered_list]) {
    const first = p(schema.text('先頭'))
    const last = p(schema.text('末尾'), n.hard_break.create(), n.empty_inline.create())
    const nested = n.ordered_list.create(null, [item(p()), item(last, ...nonParagraphs())])
    const list = type.create(null, [
      item(...nonParagraphs()), item(n.quote.create(null, first), nested), item(...nonParagraphs()), item(),
    ])
    const { start, end, selection } = boundary(list, p(schema.text('後')))
    assertCaret(listParagraphCursor(start, 'first'), first, 0)
    assertCaret(listParagraphCursor(end, 'last'), last, last.content.size)
    assertCaret(selection, last, last.content.size)
  }
})

test('an empty paragraph in a nested list is a valid target from either side', () => {
  const empty = p()
  const inner = n.bullet_list.create(null, item(empty))
  const list = n.ordered_list.create(null, [item(), item(inner), item()])
  const { start, selection } = boundary(list, p())
  assertCaret(listParagraphCursor(start, 'first'), empty, 0)
  assertCaret(selection, empty, 0)
})

test('the gap before a list survives bookmark resolution and leads to the first paragraph', () => {
  const first = p(schema.text('先頭'))
  const list = n.bullet_list.create(null, item(first))
  const { end, selection } = boundary(n.horizontal_rule.create(), list)
  assert.ok(selection instanceof GapCursor)
  const restored = selection.getBookmark().resolve(end.doc)
  assert.ok(restored instanceof GapCursor)
  assertCaret(listParagraphCursor(restored.$head, 'first'), first, 0)
})

test('a list without paragraphs only falls back to its immediate sibling paragraph when leaving the list', () => {
  const lists = [n.bullet_list.create(), n.ordered_list.create(null, item()), n.bullet_list.create(null, item(...nonParagraphs()))]
  for (const list of lists) {
    const next = p(schema.text('後'))
    const { start, end, selection } = boundary(list, next)
    assert.equal(listParagraphCursor(start, 'first'), null)
    assert.equal(listParagraphCursor(end, 'last'), null)
    assertCaret(selection, next, 0)
    assert.equal(boundary(list, n.horizontal_rule.create(), next).selection, null)
    assert.equal(boundary(list).selection, null)
  }
})

function editor() {
  let state = createEditorState({
    schema_version: 9,
    'doc-root': { type: 'section', heading: { level: 1, title: '' }, anchor: 'root', children: [
      { type: 'quote', key: 'quote', children: [
        { type: 'code_block', key: 'code', language: 'plaintext', text: '' },
        { type: 'table', header: { metadata: { key: 'table' }, settings: {} }, body: { rows: [] } },
      ] },
      { type: 'paragraph', key: 'next', children: [{ type: 'text', key: 'leaf', text: 'next' }] },
    ] },
  })
  const view = {
    editable: true, get state() { return state },
    dispatch(tr: Transaction) { state = state.apply(tr) },
  } as EditorView
  const quote = state.doc.child(0).child(1)
  const inside = 1 + state.doc.child(0).child(0).nodeSize + 1
  function after(pos: number) {
    const selection = afterBlock(state.doc, pos)
    assert.ok(selection)
    view.dispatch(state.tr.setSelection(selection))
  }
  return { view, quote, inside, after }
}

test('afterBlock reuses only an immediate sibling paragraph, without leaving a nested container', () => {
  const { view, after, quote, inside } = editor()
  const original = view.state.doc
  after(inside + quote.content.size)
  assert.ok(view.state.selection instanceof GapCursor)
  assert.equal(view.state.selection.$head.parent, quote)
  after(inside + quote.content.size + 1)
  const cursor = view.state.selection
  assert.ok(cursor instanceof TextSelection)
  assert.equal(cursor.$head.parent.textContent, 'next')
  assert.equal(cursor.$head.parentOffset, 0)
  assert.equal(view.state.doc, original)
  assert.equal(undoDepth(view.state), 0)
})

test('IME confirmation and modified Enter leave a gap alone, ordinary Enter inserts a keyed paragraph at the gap', () => {
  const { view, after, quote, inside } = editor()
  after(inside + quote.child(0).nodeSize)
  const original = view.state.doc
  const enter = (options: Partial<KeyboardEvent>) => blockCursorPlugin.props.handleKeyDown!.call(
    blockCursorPlugin, view, { key: 'Enter', ...options } as KeyboardEvent)
  for (const options of [{ isComposing: true }, { keyCode: 229 }, { ctrlKey: true }, { defaultPrevented: true }]) {
    assert.equal(enter(options), false)
    assert.equal(view.state.doc, original)
  }
  assert.ok(enter({}))
  const children = view.state.doc.child(0).child(1).children
  assert.deepEqual(children.map(n => n.type.name), ['code_block', 'paragraph', 'table'])
  assert.ok(children[1].attrs.key)
  assert.equal(view.state.selection.$head.parent, children[1])
  assert.equal(undoDepth(view.state), 1)
})
