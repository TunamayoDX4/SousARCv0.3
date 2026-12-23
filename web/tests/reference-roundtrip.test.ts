import assert from 'node:assert/strict'
import { test } from 'node:test'
import { closeHistory, redo, undo, undoDepth } from 'prosemirror-history'
import type { Slice } from 'prosemirror-model'
import { TextSelection, type Command, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { editorClipboardGuard } from '../src/editor/editorClipboard.ts'
import { identityPlugin } from '../src/editor/identity.ts'
import { defineExport, newExportId, selectionTarget } from '../src/editor/referenceActions.ts'
import { invalidExports, targetBlocks, targetIndex } from '../src/editor/referenceTargets.ts'
import { newKey } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { insertTableBand, tableAxisActions } from '../src/editor/tableAxis.ts'
import type { BlockNode, EditableBody, InlineNode, TableCell, TableNode } from '../src/reader/types.ts'
import { selectRange } from '../src/references/rangeTarget.ts'
import type { InlineReferenceNode } from '../src/references/types.ts'

const reference: InlineReferenceNode['ref'] = {
  kind: 'retrieve', document: '01900123-4567-7000-8000-000000000001',
  target: { kind: 'range', parent: newKey(), start: { key: newKey(), offset: 1 }, end: { key: newKey(), offset: 2 } },
  basis: 'a'.repeat(64),
}
const text = (text: string): InlineNode<true> => ({ type: 'text', key: newKey(), text })
const contents = (): InlineNode<true>[] => [text('前'), { type: 'inline_reference', key: newKey(), ref: reference }, text('後')]
const paragraph = () => ({ type: 'paragraph' as const, key: newKey(), children: contents() })
const cell = (): TableCell<true> => ({ type: 'table_cell', key: newKey(), children: contents() })
const table = (...cols: TableCell<true>[]): TableNode<true> => ({ type: 'table',
  header: { metadata: { key: newKey() }, settings: {} }, body: { rows: [{ type: 'table_row', key: newKey(), cols }] } })
const body = (...children: BlockNode<true>[]): EditableBody => ({ schema_version: 13,
  'doc-root': { type: 'section', anchor: newKey(), heading: { level: 1, title: '本文' }, children } })

function editor(input: EditableBody) {
  let state = createEditorState(input)
  const dispatch = (tr: Transaction) => {
    state = state.apply(tr)
    state.doc.check()
    assert.ok(bodyToDoc(docToBody(state.doc)).eq(state.doc))
  }
  const view = { get state() { return state }, dispatch, focus() {} } as EditorView
  return {
    view, dispatch,
    get state() { return state },
    get body() { return docToBody(state.doc) },
    start(key: string) {
      let at = -1
      state.doc.descendants((node, pos) => { if (node.attrs.key === key) at = pos + 1 })
      assert.ok(at > 0)
      return at
    },
    select(key: string, from: number, to = from) {
      const start = this.start(key)
      dispatch(state.tr.setSelection(TextSelection.create(state.doc, start + from, start + to)))
    },
    define(kind: Parameters<typeof selectionTarget>[1] = 'range', id = newExportId()) {
      const target = selectionTarget(state, kind)
      assert.ok(target)
      const tr = defineExport(state, id, { name: '対象', target })
      assert.ok(tr)
      dispatch(closeHistory(tr))
      return id
    },
    selected(id: string) {
      const target = this.body.metadata!.exports!.find(item => item.id === id)!.target
      assert.equal(target.kind, 'range')
      return selectRange(this.body, target)?.inlines
    },
    copy() {
      return editorClipboardGuard.props.transformCopied!.call(editorClipboardGuard, state.selection.content(), view)
    },
    paste(slice: Slice) {
      const guard = editorClipboardGuard.props
      const guarded = guard.transformPasted!.call(editorClipboardGuard, slice, view, false)
      const props = identityPlugin.props
      const pasted = props.transformPasted!.call(identityPlugin, guarded, view, false)
      const event = {} as ClipboardEvent
      assert.ok(guard.handlePaste!.call(editorClipboardGuard, view, event, pasted) ||
        props.handlePaste!.call(identityPlugin, view, event, pasted))
    },
    run(command: Command) { assert.ok(command(state, dispatch)) },
    roundtrip(before: EditableBody, depth: number) {
      const after = this.body
      assert.equal(undoDepth(state), depth + 1)
      this.run(undo)
      assert.deepEqual(this.body, before)
      this.run(redo)
      assert.deepEqual(this.body, after)
    },
  }
}

function assertFreshCopy(copy: InlineNode<true>[], original: InlineNode<true>[]) {
  assert.equal(copy.length, original.length)
  for (const [i, node] of copy.entries()) {
    assert.deepEqual({ ...node, key: original[i].key }, original[i])
    assert.ok(!original.some(item => item.key === node.key))
  }
  assert.equal(new Set(copy.map(node => node.key)).size, copy.length)
}

test('copying inlines to the start of a paragraph export leaves the export on the original inlines', () => {
  const source = paragraph(), e = editor(body(source))
  e.select(source.key, 0, 3)
  const id = e.define()
  const before = e.body, depth = undoDepth(e.state), copied = e.copy()
  e.select(source.key, 0)
  e.paste(copied)
  const block = e.body['doc-root'].children[0]
  assert.equal(block.type, 'paragraph')
  assertFreshCopy(block.children.slice(0, 3), source.children)
  assert.deepEqual(block.children.slice(3), source.children)
  assert.deepEqual(e.selected(id), source.children)
  assert.deepEqual(invalidExports(e.body), [])
  e.roundtrip(before, depth)
})

for (const destination of ['paragraph', 'cell'] as const) {
  test(`pasting an equal range into a ${destination} detaches its export until explicitly repaired`, () => {
    const p = paragraph(), c = cell(), e = editor(body(p, table(c)))
    const [source, target] = destination === 'cell' ? [p, c] : [c, p]
    e.select(source.key, 0, 3)
    const sourceId = e.define(), copied = e.copy()
    e.select(target.key, 0, 3)
    const targetId = e.define()
    const before = e.body, depth = undoDepth(e.state)
    e.paste(copied)
    assert.deepEqual(e.selected(sourceId), source.children)
    assert.equal(e.selected(targetId), undefined)
    assert.deepEqual(invalidExports(e.body).map(item => item.id), [targetId])
    e.roundtrip(before, depth)

    const draft = e.body, reopened = editor(draft)
    assert.deepEqual(invalidExports(reopened.body).map(item => item.id), [targetId])
    reopened.select(target.key, 0, 3)
    reopened.define('range', targetId)
    const selected = reopened.selected(targetId)!
    assertFreshCopy(selected, source.children)
    assert.ok(selected.every(node => !target.children.some(old => old.key === node.key)))
    assert.deepEqual(reopened.selected(sourceId), source.children)
    assert.deepEqual(invalidExports(reopened.body), [])
    assert.deepEqual(reopened.body.metadata!.exports!.map(item => item.id), [sourceId, targetId])
    reopened.roundtrip(draft, 0)
  })
}

test('copying a row above itself retains row and range exports on the original cell across history', () => {
  const original = cell(), input = table(original), e = editor(body(input))
  e.select(original.key, 0, 3)
  const rangeId = e.define()
  const rowId = e.define('row')
  const before = e.body, depth = undoDepth(e.state)
  const at = tableAxisActions.target(e.state, e.start(original.key))!
  const copied = tableAxisActions.copy(e.view, at, 'row')!
  assert.ok(insertTableBand(e.view, at, 'row', copied.content.firstChild!))
  const result = e.body['doc-root'].children[0]
  assert.equal(result.type, 'table')
  const [copy, retained] = result.body.rows
  assert.notEqual(copy.key, retained.key)
  assert.deepEqual(retained, input.body.rows[0])
  const pasted = copy.cols[0]
  assert.equal(pasted.type, 'table_cell')
  assert.notEqual(pasted.key, original.key)
  assertFreshCopy(pasted.children, original.children)
  assert.deepEqual(e.selected(rangeId), original.children)
  const rowTarget = e.body.metadata!.exports!.find(item => item.id === rowId)!.target
  assert.deepEqual(targetBlocks(targetIndex(e.body), rowTarget), [input])
  assert.deepEqual(invalidExports(e.body), [])
  e.roundtrip(before, depth)
})
