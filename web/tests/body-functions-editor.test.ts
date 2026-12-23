import assert from 'node:assert/strict'
import { test } from 'node:test'
import { GapCursor } from 'prosemirror-gapcursor'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { Fragment, Slice } from 'prosemirror-model'
import { NodeSelection, TextSelection, type Command, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody, functionPositions } from '../src/editor/adapter.ts'
import { calculatedOutput, canInsertFunction, editBodyFunction, placeholderOutput, prepareBodyFunction } from '../src/editor/bodyFunctions.ts'
import { headingCommand, inlineCommand } from '../src/editor/commands.ts'
import { inspectionPosition } from '../src/editor/editorAnchors.ts'
import { applyFunction, functionTarget, restoreFunctionText } from '../src/editor/functionCells.ts'
import { canCopyFunctions, confirmFunctionLoss, copyFunctionValues, displayedFunctions, outputUsages } from '../src/editor/functionClipboard.ts'
import { readRegion, referencedNames, regionIssue, resultExpression, type BodyFunction } from '../src/editor/functionRegion.ts'
import { defineExport, newExportId, selectionTarget } from '../src/editor/referenceActions.ts'
import { rangePickerText } from '../src/editor/referencePickerModel.ts'
import { invalidExports, selectedOutput, targetBlocks, targetIndex } from '../src/editor/referenceTargets.ts'
import { currentBody } from '../src/migration/bodyVersion.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { normalizeTableSlice, rejectedTableSlice } from '../src/editor/tableClipboard.ts'
import { containsFormulas, functionRegions } from '../src/functions/values.ts'
import type { BlockNode, EditableBody, FunctionOutput, InlineFunction, InlineNode, TableNode } from '../src/reader/types.ts'

const text = (text: string) => ({ type: 'text' as const, key: newKey(), text })
const paragraph = (...children: InlineNode<true>[]) => ({ type: 'paragraph' as const, key: newKey(), children })
const body = (...children: BlockNode<true>[]): EditableBody => ({
  schema_version: 14, 'doc-root': { type: 'section', anchor: newKey(), heading: { level: 1, title: '本' }, children },
})
const inline = (): InlineFunction => ({ type: 'inline_function', key: newKey(), outputs: [placeholderOutput()] })
const list = (): FunctionOutput => ({
  key: newKey(), name: '人物', kind: 'blocks',
  formula: { language_version: 3, source: 'list_of(column(table("people0000A"), "名前"))' },
})
const table = (): TableNode<true> => ({
  type: 'table', header: { metadata: { key: newKey() }, settings: { header_position: 'first_row' } },
  body: { rows: ['列', '値'].map(value => ({ type: 'table_row', key: newKey(),
    cols: [{ type: 'table_cell', key: newKey(), children: [text(value)] }] })) },
})
function position(state: EditorState, key: string) {
  let at = -1
  state.doc.descendants((node, pos) => { if (node.attrs.key === key) at = pos })
  assert.ok(at > 0)
  return at
}
function select(state: EditorState, from: number, to = from) {
  return state.apply(state.tr.setSelection(TextSelection.create(state.doc, from, to)))
}
function run(state: EditorState, command: Command) {
  let next: EditorState | undefined
  assert.ok(command(state, tr => { next = state.apply(tr) }))
  assert.ok(next)
  next.doc.check()
  return next
}
function change(state: EditorState, region: BodyFunction) {
  const before = undoDepth(state)
  const prepared = prepareBodyFunction(editBodyFunction(state) ?? { state, type: region.type }, region)
  assert.ok(prepared)
  assert.equal(undoDepth(state), before)
  assert.equal(prepared.body.schema_version, 14)
  assert.equal(functionPositions(bodyToDoc(prepared.body)).get(region.outputs[0].key), prepared.tr.selection.from)
  const next = state.apply(prepared.tr)
  assert.ok(next.selection instanceof NodeSelection)
  assert.deepEqual(readRegion(next.selection.node), region)
  assert.equal(undoDepth(next), before + 1)
  next.doc.check()
  assert.ok(bodyToDoc(docToBody(next.doc)).eq(next.doc))
  const undone = run(next, undo)
  assert.ok(undone.doc.eq(state.doc))
  assert.ok(run(undone, redo).doc.eq(next.doc))
  return next
}

test('trial inserts a valid placeholder, applies only successful output types and versions, and never saves a value', () => {
  const p = paragraph(text('合計です。'))
  const original = { ...body(p), schema_version: 10 as const }
  let state = createEditorState(original)
  state = select(state, position(state, p.key) + 3)
  const region = inline()
  const output = region.outputs[0]
  const trial = prepareBodyFunction({ state, type: region.type }, region)!
  assert.deepEqual(functionRegions(trial.body), [region])
  assert.equal(output.formula.source, '0')
  assert.deepEqual(docToBody(state.doc), original)
  const key = output.key
  const source = '1 + 2'
  assert.equal(calculatedOutput(output, source, {}), undefined)
  assert.equal(calculatedOutput(output, source, { failed: true }), undefined)
  assert.equal(calculatedOutput(output, source, { languageVersion: 1,
    results: { [key]: { kind: 'error', message: '循環', start: 0, end: 1 } } }), undefined)
  const value = calculatedOutput(output, source, { languageVersion: 1, results: { [key]: { kind: 'number', text: '3' } } })
  assert.ok(value)
  assert.deepEqual(value, { key, kind: 'number', formula: { language_version: 1, source } })
  const next = change(state, { ...region, outputs: [value] })
  const saved = docToBody(next.doc)
  assert.ok(containsFormulas(saved))
  assert.throws(() => bodyToDoc({ ...saved, schema_version: 13 }), /v14/)
  assert.equal(docToBody(run(next, undo).doc).schema_version, 10)
  assert.equal(headingCommand(2)(next), false)
  assert.equal(functionTarget(next), null)
})

test('a styled paragraph splits around an unmarked atom and a block without losing keys or adjacent prose', () => {
  const p = paragraph({ type: 'link', key: newKey(), href: 'https://example.org', children: [text('左右')] })
  let state = createEditorState(body(p))
  const start = position(state, p.key) + 1
  state = select(state, start + 1)
  const region = inline()
  const inserted = change(state, region)
  const line = docToBody(inserted.doc)['doc-root'].children[0]
  assert.equal(line.type, 'paragraph')
  const [left, middle, right] = line.children
  assert.equal(left.type, 'link')
  assert.equal(right.type, 'link')
  assert.notEqual(left.key, right.key)
  assert.deepEqual(middle, region)
  const bold = run(select(inserted, start, start + 3), inlineCommand('strong'))
  assert.deepEqual(functionRegions(docToBody(bold.doc)), [region])
  assert.deepEqual(bold.doc.nodeAt(start + 1)?.marks, [])
  const renamed = { ...region, name: '統計', outputs: [{ ...region.outputs[0], name: '合計' }] }
  const edited = change(inserted, renamed)
  const block = change(edited, { ...renamed, type: 'block_function' })
  assert.deepEqual(block.doc.firstChild!.children.slice(1).map(node => node.textContent), ['左', '［関数］', '右'])
  assert.equal(block.doc.firstChild!.child(1).attrs.key, p.key)
  const restored = change(block, renamed)
  assert.deepEqual(functionRegions(docToBody(restored.doc)), [renamed])
  assert.equal(restored.doc.firstChild!.child(1).textContent, '左［関数］')
})

test('only paragraph boundaries and ordinary block gaps permit insertion, never partial ruby, grapheme, table or heading', () => {
  const p = paragraph({ type: 'ruby', reading: 'あおば', key: newKey(), children: [text('青葉')] }, text('😀'))
  const t = table()
  const state = createEditorState(body(p, t))
  const start = position(state, p.key) + 1
  for (const at of [2, start + 1, start + 3, ...t.body.rows.map(row => position(state, row.key) + 2)]) {
    const invalid = select(state, at)
    assert.equal(canInsertFunction(invalid, 'inline_function'), false)
    assert.equal(canInsertFunction(invalid, 'block_function'), false)
  }
  const gap = state.apply(state.tr.setSelection(new GapCursor(state.doc.resolve(1 + state.doc.firstChild!.content.size))))
  assert.equal(canInsertFunction(gap, 'inline_function'), false)
  change(gap, { ...inline(), type: 'block_function' })
  const atom = schema.nodes.inline_function.create(inline())
  assert.equal(schema.nodes.table_cell.validContent(Fragment.from(atom)), false)
  assert.equal(schema.nodes.table_header.validContent(Fragment.from(atom)), false)
  assert.equal(schema.nodes.code_block.validContent(Fragment.from(atom)), false)
  assert.equal(schema.nodes.caption.validContent(Fragment.from(atom)), false)
  assert.equal(schema.nodes.inline_function.spec.parseDOM, undefined)
  assert.equal(schema.nodes.block_function.spec.parseDOM, undefined)
})

test('optional names keep original spelling and multiple outputs enforce Unicode length, NFC and count', () => {
  const region = inline()
  assert.equal(regionIssue(region), undefined)
  assert.equal(regionIssue({ ...region, name: '😀'.repeat(128) }), undefined)
  for (const name of ['', '　 ', 'a\nb', 'a\u2028b', '😀'.repeat(129), '\ud800']) {
    assert.ok(regionIssue({ ...region, name }))
    assert.ok(regionIssue({ ...region, outputs: [{ ...region.outputs[0], name }] }))
  }
  const a = { ...region.outputs[0], name: ' が　' }
  const b = { ...list(), name: 'か\u3099' }
  const block = { ...region, type: 'block_function' as const }
  assert.ok(regionIssue({ ...block, outputs: [a, b] }))
  assert.ok(regionIssue({ ...block, outputs: [region.outputs[0], b] }))
  assert.ok(regionIssue({ ...region, outputs: [b] }))
  assert.ok(regionIssue({ ...region, outputs: [a, { ...placeholderOutput(), name: 'B' }] }))
  const outputs = Array.from({ length: 32 }, (_, i) => ({ ...placeholderOutput(), name: String(i) }))
  assert.equal(regionIssue({ ...block, outputs }), undefined)
  assert.ok(regionIssue({ ...block, outputs: [...outputs, a] }))
  assert.ok(regionIssue({ ...block, outputs: [] }))
})

test('block order changes preserve result references and inspection selects the exact output inside a closed frame', () => {
  const a = { ...placeholderOutput(), name: '合計' }, b = list()
  const region = { ...inline(), type: 'block_function' as const, name: '集計', outputs: [a, b] }
  const original = body({ type: 'collapse', key: newKey(), default_close: true, children: [region] })
  let state = createEditorState(original)
  const pos = position(state, region.key)
  for (const output of region.outputs) {
    const target = { key: output.key, kind: 'formula' as const, revision: 'r' }
    assert.equal(functionPositions(state.doc).get(output.key), pos)
    assert.equal(inspectionPosition(state, original['doc-root'].anchor, target), pos)
    assert.equal(inspectionPosition(state, newKey(), target), undefined)
    assert.equal(inspectionPosition(state, original['doc-root'].anchor, { ...target, key: region.key }), undefined)
  }
  state = state.apply(state.tr.setSelection(NodeSelection.create(state.doc, pos)))
  assert.equal(editBodyFunction(state, b.key)?.outputKey, b.key)
  assert.equal(editBodyFunction(state, newKey()), null)
  const moved = { ...region, name: '改名', outputs: [b, { ...a, name: '総和' }] }
  const next = change(state, moved)
  assert.equal(resultExpression(moved, moved.outputs[1]), resultExpression(region, a))
  const ref = resultExpression(region, a)
  assert.deepEqual(referencedNames(ref + ' + 1', [moved]), ['改名 › 総和'])
  assert.deepEqual(referencedNames(JSON.stringify(ref), [moved]), [])
  assert.deepEqual(referencedNames(ref.replace('number', 'text'), [moved]), [])
  assert.deepEqual(referencedNames(ref.replace(region.key, newKey()), [moved]), [])
  assert.equal(resultExpression(region, b), `result("${region.key}", "${b.key}", "blocks")`)
  assert.equal(prepareBodyFunction(editBodyFunction(next)!, { ...moved, type: 'inline_function' }), undefined)
})

test('a range export keeps its atom endpoint on edits and detaches on block conversion', () => {
  const region = inline()
  const p = paragraph(text('前'), region, text('後'))
  const picker = rangePickerText(p.children)
  assert.equal(picker.display, '前［関数］後')
  assert.equal(picker.toSource(2), undefined)
  assert.equal(picker.toSource(5), 2)
  let state = createEditorState(body(p))
  const pos = position(state, region.key)
  state = select(state, pos, pos + 1)
  const target = selectionTarget(state, 'range')
  assert.equal(target?.kind, 'range')
  assert.equal(target.start.key, region.key)
  state = state.apply(defineExport(state, newExportId(), { name: '文中', target })!)
  state = state.apply(state.tr.setSelection(NodeSelection.create(state.doc, pos)))
  const edited = change(state, { ...region, name: '改名' })
  assert.deepEqual(invalidExports(docToBody(edited.doc)), [])
  const block = change(edited, { ...region, type: 'block_function' })
  assert.equal(invalidExports(docToBody(block.doc)).length, 1)
})

test('plain formulas stay text, active clipboard slices are rejected and normal copies contain only the displayed values', () => {
  const a = inline(), b = list(), c = { ...placeholderOutput(), name: '数' }
  const block = { ...inline(), type: 'block_function' as const, outputs: [b, c] }
  const literal = resultExpression(a, a.outputs[0])
  const p = paragraph(text(literal), a)
  const state = createEditorState(body(p, block))
  const view = { state } as EditorView
  const slice = new Slice(state.doc.firstChild!.content.cut(state.doc.firstChild!.firstChild!.nodeSize), 0, 0)
  assert.equal(canCopyFunctions(slice, view), false)
  assert.equal(normalizeTableSlice(slice), rejectedTableSlice)
  assert.equal(normalizeTableSlice(new Slice(Fragment.from(state.doc.nodeAt(position(state, a.key))!), 0, 0)), rejectedTableSlice)
  assert.equal(copyFunctionValues(slice, view).size, 0)
  const rendered = { type: 'strong' as const, key: newKey(), children: [text('24')] }
  displayedFunctions.set(view, { doc: state.doc, results: {
    [a.outputs[0].key]: { kind: 'inline', children: [rendered] },
    [b.key]: { kind: 'blocks', children: [{ type: 'list', ordered: false, children: [
      { type: 'list_item', children: [paragraph(text('人物'))] }, { type: 'list_item', children: [paragraph()] },
    ] }] },
    [c.key]: { kind: 'number', text: '72' },
  } })
  const copy = copyFunctionValues(slice, view)
  assert.equal(canCopyFunctions(slice, view), true)
  assert.notEqual(normalizeTableSlice(copy), rejectedTableSlice)
  assert.doesNotMatch(JSON.stringify(copy.toJSON()), /inline_function|block_function|formula|list_of/)
  assert.equal(copy.content.child(0).textContent, literal + '24')
  assert.ok(schema.marks.strong.isInSet(copy.content.child(0).lastChild!.marks))
  assert.equal(copy.content.child(1).type.name, 'bullet_list')
  assert.equal(copy.content.child(1).childCount, 2)
  assert.equal(copy.content.child(2).textContent, '72')
  assert.equal(functionRegions(docToBody(state.doc)).length, 2)
})

test('data cells can reference named output keys with language 3 and retain their cell identity on restore', () => {
  const t = table(), region = inline()
  const cell = t.body.rows[1].cols[0]
  assert.equal(cell.type, 'table_cell')
  const state = createEditorState({ ...body(t), schema_version: 12 })
  const source = resultExpression(region, region.outputs[0]) + ' + 1'
  const start = select(state, position(state, cell.key) + 1)
  const next = run(start, applyFunction(source, 3))
  assert.equal(next.doc.attrs.version, 14)
  assert.equal(functionTarget(next)?.source, source)
  assert.ok(bodyToDoc(docToBody(next.doc)).eq(next.doc))
  assert.deepEqual(docToBody(run(next, undo).doc), docToBody(start.doc))
  const restored = run(next, restoreFunctionText)
  assert.equal(functionTarget(restored)?.cell.attrs.key, cell.key)
  assert.equal(functionTarget(restored)?.cell.textContent, source)
  assert.equal(containsFormulas(docToBody(restored.doc)), false)
})

test('deletion warns about actual consumers only, and Undo restores keys without binding a new same-name output', () => {
  const a = { ...inline(), name: '元' }, b = { ...inline(), name: '利用' }, c = inline()
  const key = a.outputs[0].key
  const ref = resultExpression(a, a.outputs[0])
  b.outputs[0].formula = { language_version: 3, source: ref + ' + 1' }
  c.outputs[0].formula = { language_version: 1, source: JSON.stringify(ref) }
  c.outputs[0].kind = 'text'
  let state = createEditorState(body(paragraph(a, b, c)))
  assert.deepEqual(outputUsages(state.doc, new Map([[key, a.key]])), ['利用 › ' + b.outputs[0].key])
  assert.deepEqual(outputUsages(state.doc, new Map([[key, c.key]])), [])
  state = state.apply(state.tr.setSelection(NodeSelection.create(state.doc, position(state, a.key))))
  let prompt = ''
  const view = { state, dom: { ownerDocument: { defaultView: { confirm(message: string) { prompt = message; return false } } } } } as unknown as EditorView
  const tr = state.tr.deleteSelection()
  assert.equal(confirmFunctionLoss(view, tr), false)
  assert.match(prompt, /本文関数の出力1件.*\n.*利用/)
  const deleted = state.apply(tr)
  assert.equal(functionPositions(deleted.doc).has(key), false)
  assert.deepEqual(docToBody(run(deleted, undo).doc), docToBody(state.doc))
  const recreated = change(deleted, { ...inline(), name: '元' })
  assert.equal(functionPositions(recreated.doc).has(key), false)
  assert.deepEqual(functionRegions(docToBody(recreated.doc)).slice(-2), [b, c])
})

test('block insertion over a text range preserves both remaining sides and rejects stale or invalid definitions', () => {
  for (const [from, to, expected] of [
    [0, 1, ['［関数］', '中右']], [1, 2, ['左', '［関数］', '右']], [2, 3, ['左中', '［関数］']], [0, 3, ['［関数］']],
  ] as const) {
    const p = paragraph(text('左中右'))
    const initial = createEditorState(body(p))
    const pos = position(initial, p.key) + 1
    const region = { ...inline(), type: 'block_function' as const }
    const next = change(select(initial, pos + from, pos + to), region)
    assert.deepEqual(next.doc.firstChild!.children.slice(1).map(node => node.textContent), expected)
    const edit = editBodyFunction(next)!
    assert.equal(prepareBodyFunction(edit, { ...region, key: newKey() }), undefined)
    const computed = { ...region.outputs[0], value: 123 }
    assert.equal(prepareBodyFunction(edit, { ...region, outputs: [computed] }), undefined)
    assert.ok(regionIssue({ ...region, outputs: [{ ...placeholderOutput(), key: region.key }] }))
  }
})

test('輸出は指定した出力だけを表示し、履歴復元の際も同名の別の出力で置き換えない', () => {
  const total = { ...placeholderOutput(), name: '合計' }
  const region = { type: 'block_function' as const, key: newKey(), outputs: [total, list()] }
  const target = { kind: 'result' as const, region: region.key, output: total.key }
  const state = createEditorState(body(region))
  const exported = docToBody(state.apply(defineExport(state, newExportId(), { target, name: '統計' })!).doc)
  const index = targetIndex(exported)
  assert.deepEqual(outputUsages(bodyToDoc(exported), new Map([[total.key, region.key]])), ['輸出「統計」'])
  assert.deepEqual(selectedOutput(index, target), total)
  assert.deepEqual(targetBlocks(index, target), [{ ...region, outputs: [total] }])
  assert.equal(targetBlocks(index, { ...target, region: newKey() }), null)
  assert.deepEqual(invalidExports(exported), [])
  const lost = currentBody({ ...body(), schema_version: 13, metadata: exported.metadata })
  assert.equal(lost.schema_version, 14)
  assert.deepEqual(invalidExports(lost), exported.metadata!.exports)
  const other = { ...region, outputs: [{ ...total, key: newKey() }] }
  assert.deepEqual(invalidExports({ ...body(other), metadata: exported.metadata }), exported.metadata!.exports)
})
