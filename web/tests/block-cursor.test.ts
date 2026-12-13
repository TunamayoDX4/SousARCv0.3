import assert from 'node:assert/strict'
import { test } from 'node:test'
import { GapCursor } from 'prosemirror-gapcursor'
import { undoDepth } from 'prosemirror-history'
import { TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { blockCursorPlugin } from '../src/editor/blockCursor.ts'
import { afterBlock } from '../src/editor/blockPosition.ts'
import { createEditorState } from '../src/editor/state.ts'

function editor() {
  let state = createEditorState({
    schema_version: 4,
    'doc-root': { type: 'section', heading: { level: 1, title: '' }, anchor: 'root', children: [
      { type: 'quote', key: 'quote', children: [
        { type: 'code_block', key: 'code', language: 'plaintext', text: '' },
        { type: 'table', anchor: 'table', header_position: 'none', children: [] },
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
  const after = (pos: number) => view.dispatch(state.tr.setSelection(afterBlock(state.doc, pos)))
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
