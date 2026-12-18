import assert from 'node:assert/strict'
import { test } from 'node:test'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { docToBody } from '../src/editor/adapter.ts'
import { applyLinkPaste, applyPickedLink, linkPasteHandler } from '../src/editor/editorLinkPaste.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'
import type { ResolvedLink } from '../src/reader/linkService.ts'
import type { BlockNode, EditableBody, InlineNode, TableCell, TableCellBlock } from '../src/reader/types.ts'

type Inline = InlineNode<true>
type Block = BlockNode<true>
const destination = { href: 'sarcdoc:01a1cdde-1b0b-785f-8e2f-24c05700a1e5', label: '文書名' }
const heading = { ...destination, href: destination.href + '#AAAAAAAAAAA' }
const previous = 'https://example.com/previous'
const text = (value: string): Inline => ({ type: 'text', key: newKey(), text: value })
const style = (type: 'strong' | 'italic', ...children: Inline[]): Inline => ({ type, key: newKey(), children })
const link = (href: string, ...children: Inline[]) => ({ type: 'link' as const, key: newKey(), href, children })
const paragraph = (...children: Inline[]): Extract<TableCellBlock<true>, { type: 'paragraph' }> => ({ type: 'paragraph', key: newKey(), children })
const cell = (children: Inline[], colspan?: number): TableCell<true> =>
  ({ type: 'table_cell', key: newKey(), children: [paragraph(...children)], ...(colspan && { colspan }) })

function fixture(...children: Block[]) {
  const original: EditableBody = { schema_version: 9, 'doc-root': { type: 'section', anchor: newKey(),
    heading: { level: 1, title: '題名' }, children } }
  let state = createEditorState(original)
  const transactions: Transaction[] = []
  const view = {
    get state() { return state },
    isDestroyed: false,
    dispatch(tr: Transaction) {
      transactions.push(tr)
      state = state.apply(tr)
      state.doc.check()
    },
  } as unknown as EditorView

  function position(value: string) {
    let found: number | undefined
    state.doc.descendants((node, pos) => {
      if (node.text === value || node.attrs.key === value) found = pos
    })
    assert.notEqual(found, undefined, value)
    return found!
  }
  return {
    view, original, transactions, position,
    get body() { return docToBody(state.doc) },
    get marks() {
      const pieces: Array<[string, string | null, ...string[]]> = []
      state.doc.descendants(node => {
        if (!node.isText) return
        pieces.push([node.text!, schema.marks.link.isInSet(node.marks)?.attrs.href ?? null,
          ...node.marks.filter(mark => mark.type.name === 'strong' || mark.type.name === 'italic').map(mark => mark.type.name)])
      })
      return pieces.slice(1)
    },
    select(from: number, to = from) { view.dispatch(state.tr.setSelection(TextSelection.create(state.doc, from, to))) },
    rectangle(from: TableCell<true>, to: TableCell<true>) {
      const selection = TableRangeSelection.between(state.doc.resolve(position(from.key) + 2), state.doc.resolve(position(to.key) + 2))
      assert.ok(selection)
      view.dispatch(state.tr.setSelection(selection))
      return selection
    },
    paste(resolved: ResolvedLink) {
      const handler = linkPasteHandler(state.selection)
      assert.ok(handler)
      applyLinkPaste(view, handler, resolved)
    },
  }
}

for (const resolved of [destination, heading]) {
  test(`picking ${resolved === heading ? 'a heading' : 'a document'} inserts the same document title as paste and isolates undo`, () => {
    const blocks = [paragraph(text('本文'))]
    const e = fixture(...blocks)
    const p = fixture(...blocks)
    for (const editor of [e, p]) {
      editor.select(editor.position('本文') + 1)
      editor.view.dispatch(editor.view.state.tr.insertText('前'))
    }
    const before = e.body
    const start = e.transactions.length
    assert.ok(applyPickedLink(e.view, resolved))
    p.paste(resolved)
    assert.deepEqual(e.marks, [['本前', null], ['文書名', resolved.href], ['文', null]])
    assert.deepEqual(e.marks, p.marks)
    assert.ok(e.view.state.selection.eq(p.view.state.selection))
    assert.ok(e.transactions.slice(start).every(tr => tr.getMeta('paste') === undefined && tr.getMeta('uiEvent') === undefined))
    assert.ok(p.transactions.some(tr => tr.getMeta('paste') === true && tr.getMeta('uiEvent') === 'paste'))

    const after = e.body
    e.view.dispatch(e.view.state.tr.insertText('後'))
    assert.equal(undoDepth(e.view.state), 3)
    for (const expected of [after, before, e.original]) {
      assert.ok(undo(e.view.state, e.view.dispatch))
      assert.deepEqual(e.body, expected)
    }
    assert.ok(redo(e.view.state, e.view.dispatch))
    assert.ok(redo(e.view.state, e.view.dispatch))
    assert.deepEqual(e.body, after)
  })
}

test('picking and pasting cover the same styled range across paragraphs', () => {
  const blocks = [paragraph(text('前'), style('strong', link(previous, text('旧リンク')))),
    paragraph(style('italic', text('次の段落')))]
  const e = fixture(...blocks)
  const p = fixture(...blocks)
  for (const editor of [e, p]) editor.select(editor.position('旧リンク') + 1, editor.position('次の段落') + 1)
  const { selection } = e.view.state
  assert.ok(applyPickedLink(e.view, heading))
  p.paste(heading)
  assert.deepEqual(e.marks, [['前', null], ['旧', previous, 'strong'], ['リンク', heading.href, 'strong'],
    ['次', heading.href, 'italic'], ['の段落', null, 'italic']])
  assert.deepEqual(e.marks, p.marks)
  assert.ok(e.view.state.selection.eq(selection))
  assert.equal(undoDepth(e.view.state), 1)
  assert.ok(undo(e.view.state, e.view.dispatch))
  assert.deepEqual(e.body, e.original)
  assert.ok(e.view.state.selection.eq(selection))
})

test('picking retargets the existing link under an interior cursor and preserves its key and styling', () => {
  const existing = link(previous, text('旧'), style('italic', text('リンク')))
  const tail = text('末尾')
  const blocks = [paragraph(existing, tail)]
  const e = fixture(...blocks)
  const p = fixture(...blocks)
  for (const editor of [e, p]) editor.select(editor.position('リンク'))
  const unchanged = e.view.state
  assert.ok(applyPickedLink(e.view, { href: previous, label: '別の文書名' }))
  assert.equal(e.view.state, unchanged)
  assert.ok(applyPickedLink(e.view, heading))
  p.paste(heading)
  assert.deepEqual(e.body['doc-root'].children, [{ ...blocks[0], children: [{ ...existing, href: heading.href }, tail] }])
  assert.deepEqual(p.marks, [['旧', previous], ['文書名', heading.href], ['リンク', previous, 'italic'], ['末尾', null]])
  assert.ok(e.view.state.selection.eq(unchanged.selection))
  assert.equal(undoDepth(e.view.state), 1)
  assert.ok(undo(e.view.state, e.view.dispatch))
  assert.deepEqual(e.body, e.original)
})

test('picking updates a one-character link from either boundary, including the repair cursor', () => {
  for (const offset of [0, 1]) {
    const e = fixture(paragraph(link('sarcdoc:invalid', text('旧')), text('末尾')))
    e.select(e.position('旧') + offset)
    assert.ok(applyPickedLink(e.view, destination))
    assert.deepEqual(e.marks, [['旧', destination.href], ['末尾', null]])
  }
})

test('picking preserves cells and the rectangle, including a partially selected merged cell', () => {
  const merged = cell([style('strong', text('結合'))], 2), right = cell([text('右上')])
  const picture: TableCellBlock<true> = { type: 'image', key: newKey(),
    image_key: '01234567-89ab-7cde-8fab-0123456789ab', viewer_enabled: true, alt: '右上画像', element_description: '' }
  right.children = [picture]
  merged.children.push(paragraph(text('続き')))
  const left = cell([link(previous, text('左下'))]), empty = cell([]), last = cell([text('右下')])
  const table: Block = { type: 'table', header: { metadata: { key: newKey() }, settings: {} },
    body: { rows: [[merged, { type: 'dummy' as const, count: 1 }, right], [left, empty, last]].map(cols =>
      ({ type: 'table_row', key: newKey(), cols })) } }
  const e = fixture(table)
  const p = fixture(table)
  const complete = e.rectangle(last, merged)
  p.rectangle(last, merged)
  assert.ok(applyPickedLink(e.view, destination))
  p.paste(destination)
  assert.deepEqual(e.marks, [['結合', destination.href, 'strong'], ['続き', destination.href],
    ['左下', destination.href], ['右下', destination.href]])
  assert.deepEqual(e.marks, p.marks)
  assert.ok(e.view.state.selection.eq(complete))
  const saved = e.body['doc-root'].children[0]
  assert.equal(saved.type, 'table')
  assert.deepEqual(saved.body.rows[1].cols[1], empty)
  assert.deepEqual(saved.body.rows[0].cols[2], right)
  assert.ok(undo(e.view.state, e.view.dispatch))
  assert.deepEqual(e.body, e.original)
  assert.ok(e.view.state.selection.eq(complete))

  const partial = e.rectangle(right, empty)
  assert.equal(partial.area.rect.partial.length, 1)
  assert.equal(linkPasteHandler(partial), undefined)
  assert.ok(applyPickedLink(e.view, heading))
  assert.deepEqual(e.marks, [['結合', heading.href, 'strong'], ['続き', heading.href], ['左下', previous], ['右下', heading.href]])
  assert.ok(e.view.state.selection.eq(partial))
  assert.equal(undoDepth(e.view.state), 1)
  assert.ok(undo(e.view.state, e.view.dispatch))
  assert.deepEqual(e.body, e.original)
})

test('picking returns false at an unsupported caret without dispatching', () => {
  const e = fixture(paragraph(text('本文')))
  e.select(e.position('題名') + 1)
  const state = e.view.state
  const count = e.transactions.length
  assert.equal(applyPickedLink(e.view, destination), false)
  assert.equal(e.transactions.length, count)
  assert.equal(e.view.state, state)
})
