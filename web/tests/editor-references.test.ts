import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { NodeSelection, TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody, referencePositions } from '../src/editor/adapter.ts'
import { dispatchBlockChange } from '../src/editor/blockDeletion.ts'
import { freshSlice } from '../src/editor/identity.ts'
import {
  authorReference, defineExport, newExportId, referenceDestination, removeReference, selectedReference, selectionTarget,
} from '../src/editor/referenceActions.ts'
import { invalidExports, rangeTarget, targetBlocks, targetIndex } from '../src/editor/referenceTargets.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { containsFormulas } from '../src/functions/values.ts'
import type { BlockNode, EditableBody } from '../src/reader/types.ts'
import type { Reference, ReferenceNode } from '../src/references/types.ts'

const document = '01900123-4567-7000-8000-000000000001'
const links = [{ href: 'https://example.com' }]
const root = newKey()
const first = newKey(), second = newKey()
const paragraph = (key: string, text: string): BlockNode<true> => ({
  type: 'paragraph', key, children: [{ type: 'text', key: newKey(), text }],
})
const body: EditableBody = { schema_version: 10, metadata: { links }, 'doc-root': {
  type: 'section', anchor: root, heading: { level: 1, title: '本' },
  children: [paragraph(first, '春'), paragraph(second, '夏')],
} }
const range = { kind: 'blocks', parent: root, keys: [first, second] } as const
const ref: Reference = { kind: 'index', open: 2 }

function apply(state: EditorState, tr: Transaction | undefined) {
  assert.ok(tr)
  const view = {
    get state() { return state },
    dispatch(value: Transaction) { state = state.apply(value) },
  } as EditorView
  dispatchBlockChange(view, tr)
  state.doc.check()
  return state
}

function run(state: EditorState, command: Command) {
  assert.ok(command(state, tr => { state = state.apply(tr) }))
  return state
}

test('v11 round trips all authored nodes, nested references, links and exports without reader results', () => {
  const source: EditableBody = JSON.parse(readFileSync(new URL('../../crates/ssdf/tests/fixtures/functions.json', import.meta.url), 'utf8'))
  const id = newExportId()
  const target = { kind: 'heading', key: source['doc-root'].anchor } as const
  const references: Reference[] = [
    { kind: 'import', document, export_id: id },
    { kind: 'retrieve', document, target: { kind: 'blocks', parent: root, keys: [first] } },
    ref, { kind: 'index', document, open: 0 },
    { kind: 'snippet', document, mode: 'sections', query: '北 港', depth: 6, lines: 20, chars: 480, keep_breaks: false, small_heading: true },
    { kind: 'snippet', document, mode: 'headings', target },
  ]
  const nodes: ReferenceNode[] = references.map(ref => ({ type: 'block_reference', key: newKey(), ref }))
  source['doc-root'].children.push({ type: 'quote', key: newKey(), children: nodes })
  source.metadata = { links, exports: [{ name: '名前', id, target }] }
  assert.throws(() => bodyToDoc(source), /v11/)
  source.schema_version = 11
  const doc = bodyToDoc(source)
  doc.check()
  assert.ok(containsFormulas(source))
  assert.deepEqual(docToBody(doc), source)
  assert.deepEqual([...referencePositions(doc).keys()], nodes.map(node => node.key))
  assert.equal(schema.nodes.block_reference.spec.parseDOM, undefined)
  const pos = referencePositions(doc).get(nodes[0].key)!
  const selection = NodeSelection.create(doc, pos)
  assert.ok(selection.node.isLeaf && selection.node.isBlock)
  assert.ok(!JSON.stringify(selection.node.type.spec.toDOM!(selection.node)).includes(document))
  assert.equal(freshSlice(selection.content()).content.firstChild?.type, schema.nodes.paragraph)
})

test('block selection, insertion after prose and explicit replacement are distinct undoable edits', () => {
  const start = createEditorState(body)
  assert.deepEqual(selectionTarget(start), { kind: 'heading', key: root })
  const selected = start.apply(start.tr.setSelection(TextSelection.create(start.doc, 5, 9)))
  assert.deepEqual(selectionTarget(selected), range)
  assert.equal(referenceDestination(selected, true)?.previous, '春 / 夏')
  const inserted = apply(selected, authorReference(selected, ref, true))
  const original = selectedReference(inserted)!
  assert.deepEqual(docToBody(inserted.doc)['doc-root'].children, [original])
  assert.equal(docToBody(inserted.doc).schema_version, 11)
  const undone = run(inserted, undo)
  assert.deepEqual(docToBody(undone.doc), body)
  assert.ok(undone.selection.eq(selected.selection))
  assert.ok(run(undone, redo).doc.eq(inserted.doc))
  const changed = apply(inserted, authorReference(inserted, { kind: 'index', open: 0 }, true))
  assert.equal(selectedReference(changed)?.key, original.key)
  assert.equal(undoDepth(changed), 2)
  const removed = apply(changed, removeReference(changed))
  assert.deepEqual(docToBody(removed.doc)['doc-root'].children, [])
  assert.equal(docToBody(removed.doc).schema_version, 11)
  assert.ok(run(removed, undo).doc.eq(changed.doc))
  const caret = start.apply(start.tr.setSelection(TextSelection.create(start.doc, 5)))
  assert.equal(referenceDestination(caret, true), undefined)
  const after = apply(caret, authorReference(caret, ref, false))
  assert.deepEqual(docToBody(after.doc)['doc-root'].children.map(node => node.type), ['paragraph', 'block_reference', 'paragraph'])
  const partial = start.apply(start.tr.setSelection(TextSelection.create(start.doc, 6, 9)))
  assert.equal(selectionTarget(partial), undefined)
  assert.equal(authorReference(partial, ref, true), undefined)
})

test('export rename and range repair keep IDs, independent links and selection, removal only clears definitions', () => {
  const id = newExportId()
  assert.match(id, /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/)
  const state = createEditorState(body)
  const current = { name: '段落', target: { kind: 'section', key: root } } as const
  const added = apply(state, defineExport(state, id, current))
  assert.deepEqual(docToBody(added.doc).metadata, { links, exports: [{ id, ...current }] })
  assert.equal(docToBody(added.doc).schema_version, 11)
  assert.ok(state.selection.eq(added.selection))
  const next = { name: '改名', target: rangeTarget(targetIndex(body), first, second)! }
  const changed = apply(added, defineExport(added, id, next))
  assert.deepEqual(docToBody(changed.doc).metadata, { links, exports: [{ id, ...next }] })
  assert.deepEqual(docToBody(apply(changed, defineExport(changed, id, null)).doc), {
    ...body, schema_version: 11, metadata: { links, exports: [] },
  })
  assert.ok(run(changed, undo).doc.eq(added.doc))
  assert.ok(run(added, undo).doc.eq(state.doc))
  for (const name of [' ', 'A\nB', '字'.repeat(129)]) assert.equal(defineExport(state, id, { ...current, name }), undefined)
  assert.notEqual(newExportId(), id)
})

test('keys must match a contiguous sibling sequence including nested list items, with exact heading and table types', () => {
  const item = newKey(), table = newKey(), child = newKey()
  const source: EditableBody = structuredClone(body)
  source['doc-root'].children.push({ type: 'list', key: newKey(), ordered: false, children: [
    { type: 'list_item', key: item, children: [
      { type: 'table', header: { metadata: { key: table }, settings: {} }, body: { rows: [] } }, paragraph(child, '秋'),
    ] },
  ] })
  const index = targetIndex(source)
  assert.equal(rangeTarget(index, first, child), undefined)
  assert.equal(rangeTarget(index, second, first), undefined)
  assert.deepEqual(rangeTarget(index, table, child), { kind: 'blocks', parent: item, keys: [table, child] })
  assert.equal(targetBlocks(index, { kind: 'heading', key: table }), null)
  assert.equal(targetBlocks(index, { kind: 'table', key: table })?.[0].type, 'table')
  assert.deepEqual(targetBlocks(index, { kind: 'heading', key: root }), [{ ...source['doc-root'], children: [] }])
  assert.deepEqual(targetBlocks(index, { kind: 'section', key: root }), [source['doc-root']])
  source.schema_version = 11
  source.metadata = { exports: [{ id: newExportId(), name: '消失', target: rangeTarget(index, first, second)! }] }
  assert.deepEqual(invalidExports(source), [])
  source['doc-root'].children.splice(1, 0, paragraph(newKey(), '間'))
  assert.deepEqual(invalidExports(source), source.metadata.exports)
})

test('selection inside a table targets the owner and can still select or insert after the whole table', () => {
  const source: EditableBody = JSON.parse(readFileSync(new URL('../../crates/ssdf/tests/fixtures/functions.json', import.meta.url), 'utf8'))
  const start = createEditorState(source)
  let at: number | undefined
  start.doc.descendants((node, pos) => {
    if (node.type === schema.nodes.table && at === undefined) at = pos
  })
  assert.ok(at)
  const table = start.doc.nodeAt(at)!
  let cell: number | undefined
  table.descendants((node, pos) => {
    if (node.type === schema.nodes.table_cell) cell = at! + pos + 2
  })
  assert.ok(cell)
  const inside = start.apply(start.tr.setSelection(TextSelection.create(start.doc, cell)))
  assert.deepEqual(selectionTarget(inside), { kind: 'cell', table: table.attrs.anchor, key: inside.selection.$from.parent.attrs.key })
  assert.deepEqual(selectionTarget(inside, 'table'), { kind: 'table', key: table.attrs.anchor })
  assert.equal(referenceDestination(inside, false)?.from, at + table.nodeSize)
  assert.equal(authorReference(inside, ref, true), undefined)
  assert.ok(apply(inside, authorReference(inside, ref, false)).doc.nodeAt(at)?.eq(table))
})

test('limits bound sibling ranges and insertions but still permit edits at capacity', () => {
  const source: EditableBody = structuredClone(body)
  const nodes: ReferenceNode[] = Array.from({ length: 512 }, () => ({ type: 'block_reference', key: newKey(), ref }))
  source.schema_version = 11
  source['doc-root'].children = nodes
  const index = targetIndex(source)
  assert.ok(rangeTarget(index, nodes[0].key, nodes[127].key))
  assert.equal(rangeTarget(index, nodes[0].key, nodes[128].key), undefined)
  const start = createEditorState(source)
  assert.equal(authorReference(start, ref, false), undefined)
  const at = referencePositions(start.doc).get(nodes[0].key)!
  const selected = start.apply(start.tr.setSelection(NodeSelection.create(start.doc, at)))
  assert.ok(authorReference(selected, { kind: 'index', open: 1 }, true))
})

test('v12 keeps mixed formulas through reference and export edits and checks versions independently of source', () => {
  const source: EditableBody = JSON.parse(readFileSync(new URL('../../crates/ssdf/tests/fixtures/table-functions.json', import.meta.url), 'utf8'))
  const start = createEditorState(source)
  assert.deepEqual(docToBody(start.doc), source)
  assert.ok(containsFormulas(source))
  assert.throws(() => bodyToDoc({ ...source, schema_version: 11 }), /v12/)
  assert.throws(() => bodyToDoc({ ...source, schema_version: 15 } as unknown as EditableBody), /Unsupported SSDF/)
  const staleVersion = start.tr.setDocAttribute('version', 10).doc
  assert.deepEqual(docToBody(staleVersion), source)

  const id = source.metadata!.exports![0].id
  const cleared = apply(start, defineExport(start, id, null))
  assert.equal(cleared.doc.attrs.version, 12)
  const inserted = apply(cleared, authorReference(cleared, ref, false))
  assert.equal(inserted.doc.attrs.version, 12)
  assert.equal(docToBody(inserted.doc).schema_version, 12)
  assert.deepEqual(docToBody(run(run(inserted, undo), undo).doc), source)

  const report = source['doc-root'].children[1]
  assert.equal(report.type, 'table')
  const cell = report.body.rows[0].cols[0]
  assert.equal(cell.type, 'function_cell')
  Object.assign(cell.formula, { language_version: 4 })
  assert.throws(() => bodyToDoc(source), /Invalid function cell/)
})
