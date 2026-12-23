import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { NodeSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { docToBody } from '../src/editor/adapter.ts'
import { editorClipboardGuard } from '../src/editor/editorClipboard.ts'
import { confirmFunctionLoss, displayedFunctions } from '../src/editor/functionClipboard.ts'
import { identityPlugin } from '../src/editor/identity.ts'
import { createEditorState } from '../src/editor/state.ts'
import { normalizeTableSlice, rejectedTableSlice } from '../src/editor/tableClipboard.ts'
import { tablesIn } from '../src/functions/values.ts'
import type { EditableBody } from '../src/reader/types.ts'

function drag(second: boolean, ready: boolean, fixture = 'functions') {
  const body: EditableBody = JSON.parse(readFileSync(new URL(`../../crates/ssdf/tests/fixtures/${fixture}.json`, import.meta.url), 'utf8'))
  let state = createEditorState(body)
  const root = state.doc.firstChild!
  const start = 1 + root.firstChild!.nodeSize
  const end = 1 + root.content.size
  const from = second ? end - root.lastChild!.nodeSize : start
  state = state.apply(state.tr.setSelection(NodeSelection.create(state.doc, from)))
  const view = {
    get state() { return state },
    focus() {},
    posAtCoords: () => ({ pos: second ? start : end, inside: -1 }),
    dispatch(tr: Transaction) {
      assert.ok(confirmFunctionLoss(view, tr), 'moving a table must not ask to erase formulas')
      state = state.apply(tr)
      state.doc.check()
    },
  } as unknown as EditorView
  if (ready) displayedFunctions.set(view, { doc: state.doc, results: { doubled000A: { kind: 'number', text: '48' } } })
  const original = state.selection.content()
  const transfer = editorClipboardGuard.props.transformCopied!.call(editorClipboardGuard, original, view)
  view.dragging = { slice: transfer, move: true }
  function drop(moved: boolean) {
    const event = { clientX: 1, clientY: 2 } as DragEvent
    const slice = identityPlugin.props.transformPasted!.call(identityPlugin, transfer, view, false)
    return editorClipboardGuard.props.handleDrop!.call(editorClipboardGuard, view, event, slice, moved) ||
      identityPlugin.props.handleDrop!.call(identityPlugin, view, event, slice, moved)
  }
  return { body, view, original, transfer, drop }
}

for (const ready of [false, true]) {
  test(`a same-view table move preserves the full SSDF subtree (${ready ? 'computed' : 'pending'})`, () => {
    const { body, view, original, transfer, drop } = drag(!ready, ready)
    assert.equal(normalizeTableSlice(original), rejectedTableSlice)
    assert.doesNotMatch(JSON.stringify(transfer.toJSON()), /function_cell|formula|cell_offset|cell_ref/)
    if (ready) assert.match(transfer.content.firstChild!.textContent, /48/)
    else assert.equal(transfer.size, 0)
    assert.equal(drop(true), true)
    const moved = docToBody(view.state.doc)
    assert.deepEqual(tablesIn(moved), tablesIn(body).reverse())
    assert.ok(view.state.selection instanceof NodeSelection)
    assert.equal(view.state.selection.node, original.content.firstChild)
    assert.equal(undoDepth(view.state), 1)
    assert.ok(undo(view.state, view.dispatch))
    assert.deepEqual(docToBody(view.state.doc), body)
    assert.ok(redo(view.state, view.dispatch))
    assert.deepEqual(docToBody(view.state.doc), moved)
  })
}

test('copy at drop time uses fresh keys and values only, and waits for a computed projection', () => {
  const pending = drag(true, false)
  assert.equal(pending.drop(false), true)
  assert.equal(undoDepth(pending.view.state), 0)
  const { body, view, drop } = drag(false, true)
  assert.equal(drop(false), true)
  const [first, second, copy] = tablesIn(docToBody(view.state.doc))
  assert.deepEqual([first, second], tablesIn(body))
  assert.notEqual(copy.header.metadata.key, first.header.metadata.key)
  const cell = copy.body.rows[1].cols[1]
  assert.equal(cell.type, 'table_cell')
  assert.notEqual(cell.key, 'doubled000A')
  assert.deepEqual(cell.children, [{ type: 'text', key: cell.children[0].key, text: '48' }])
})

test('dragging cannot delete a changed selection or restore an obsolete formula', () => {
  for (const edit of [false, true]) {
    const { view, drop } = drag(false, true)
    const { state } = view
    view.dispatch(edit ? state.tr.insertText('更新', 2) : state.tr.setSelection(NodeSelection.create(state.doc, state.selection.to)))
    const before = view.state
    assert.equal(drop(true), true)
    assert.equal(view.state, before)
  }
})

test('moving the exported v12 table keeps its key, both formula languages and export across undo and redo', () => {
  const { body, view, drop } = drag(true, false, 'table-functions')
  assert.equal(drop(true), true)
  const moved = { ...body, 'doc-root': { ...body['doc-root'], children: tablesIn(body).reverse() } }
  assert.deepEqual(docToBody(view.state.doc), moved)
  assert.ok(undo(view.state, view.dispatch))
  assert.deepEqual(docToBody(view.state.doc), body)
  assert.ok(redo(view.state, view.dispatch))
  assert.deepEqual(docToBody(view.state.doc), moved)
})
