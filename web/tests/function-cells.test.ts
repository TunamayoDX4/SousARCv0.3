import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { Fragment, Slice } from 'prosemirror-model'
import { NodeSelection, TextSelection, type Command, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { applyFunction, functionTarget, restoreFunctionText } from '../src/editor/functionCells.ts'
import { canCopyFunctions, copyFunctionValues, displayedFunctions, replaceSelectedFunctions } from '../src/editor/functionClipboard.ts'
import { canInsertImage } from '../src/editor/imageActions.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { cellStartSelection } from '../src/editor/tableCellContent.ts'
import { normalizeTableSlice, rejectedTableSlice } from '../src/editor/tableClipboard.ts'
import { confirmTableMerge, mergeTableCells, setTableHeader, splitTableCell, tableCommand } from '../src/editor/tableCommands.ts'
import { tableFeedback } from '../src/editor/tableFeedback.ts'
import { selectedTable } from '../src/editor/tableModel.ts'
import { moveTableArrow } from '../src/editor/tableNavigation.ts'
import { extendCellRange } from '../src/editor/tableSelection.ts'
import { dataPoint, referenceExpression } from '../src/functions/references.ts'
import { inlineLabel, problemRange, tablesIn } from '../src/functions/values.ts'
import { layoutTableRows } from '../src/reader/tableGrid.ts'
import type { EditableBody } from '../src/reader/types.ts'

function fixture(): EditableBody {
  return JSON.parse(readFileSync(new URL('../../crates/ssdf/tests/fixtures/functions.json', import.meta.url), 'utf8'))
}
function select(state: EditorState, key: string) {
  let at: number | undefined
  state.doc.descendants((node, pos) => { if (node.attrs.key === key) at = pos })
  assert.ok(at)
  return state.apply(state.tr.setSelection(cellStartSelection(state.doc, at)))
}
function run(state: EditorState, command: Command) {
  let next: EditorState | undefined
  assert.ok(command(state, tr => { next = state.apply(tr) }))
  assert.ok(next)
  next.doc.check()
  return next
}

test('function conversion preserves the owner key, each history event and the exact source including line breaks', () => {
  const original = fixture()
  const start = select(createEditorState(original), 'placeCell0A')
  const source = '  cell_offset(0, -2).number()\n  + 2  '
  const applied = run(start, applyFunction(source))
  assert.ok(applied.selection instanceof NodeSelection)
  assert.equal(functionTarget(applied)?.source, source)
  assert.equal(undoDepth(applied), 1)
  assert.deepEqual(docToBody(run(applied, undo).doc), original)
  assert.ok(run(run(applied, undo), redo).doc.eq(applied.doc))
  const plain = run(applied, restoreFunctionText)
  const restored = tablesIn(docToBody(plain.doc))[0].body.rows[1].cols[2]
  assert.equal(restored.type, 'table_cell')
  assert.equal(restored.key, 'placeCell0A')
  assert.equal(restored.children.length, 1)
  assert.deepEqual(restored.children[0], { type: 'text', key: restored.children[0].key, text: source })
  assert.ok(run(plain, undo).doc.eq(applied.doc))
  const edited = run(applied, applyFunction('"one"'))
  assert.equal(undoDepth(edited), 2)
  assert.ok(run(edited, undo).doc.eq(applied.doc))
})

test('merge and split preserve only the top-left expression and confirm any loss', () => {
  const start = select(createEditorState(fixture()), 'doubled000A')
  const range = run(start, extendCellRange(0, 1))
  assert.equal(functionTarget(range), null)
  const question = run(range, mergeTableCells)
  assert.equal(tableFeedback(question)?.kind, 'confirm')
  const merged = run(question, confirmTableMerge)
  assert.equal(functionTarget(merged)?.slot.colspan, 2)
  assert.equal(functionTarget(merged)?.source, functionTarget(start)?.source)
  const row = tablesIn(docToBody(merged.doc))[0].body.rows[1]
  assert.deepEqual(row.cols[2], { type: 'dummy', count: 1 })
  const result = run(merged, splitTableCell)
  assert.equal(functionTarget(result)?.cell.attrs.key, 'doubled000A')
  const split = tablesIn(docToBody(result.doc))[0].body.rows[1]
  assert.equal(split.cols[1].type, 'function_cell')
  assert.equal(split.cols[2].type, 'table_cell')
  assert.deepEqual(split.cols[2].children, [])
  assert.ok(run(merged, undo).doc.eq(start.doc))
  const left = run(select(start, 'ageCell000A'), extendCellRange(0, 1))
  const drop = run(left, mergeTableCells)
  assert.match(tableFeedback(drop)!.message, /関数セル1件/)
  assert.equal(functionTarget(run(drop, confirmTableMerge))?.source, undefined)
})

test('repeated undo and redo keep the affected cell selected for conversion, editing and restoration', () => {
  for (const key of ['ageCell000A', 'copied0000A', 'missing000A']) {
    const start = select(createEditorState(fixture()), key)
    let state = run(start, applyFunction('1 + 2'))
    for (const command of [undo, redo, undo, redo, restoreFunctionText, undo, redo]) {
      state = run(state, command)
      const target = functionTarget(state)
      assert.equal(target?.cell.attrs.key, key)
      if (target.source) assert.ok(state.selection instanceof NodeSelection)
    }
  }
})

test('the ends of a read-only formula do not accept an image or a text caret', () => {
  const start = select(createEditorState(fixture()), 'display000A')
  for (const pos of [start.selection.from, start.selection.to]) {
    const state = start.apply(start.tr.setSelection(TextSelection.create(start.doc, pos)))
    assert.equal(canInsertImage(state), false)
    assert.equal(canInsertImage(state, 'block'), false)
    assert.ok(state.selection.eq(start.selection))
  }
  assert.ok(canInsertImage(select(start, 'ageCell000A')))
})

test('header changes and removing a header cannot silently promote a function', () => {
  const start = select(createEditorState(fixture()), 'heading001A')
  assert.equal(functionTarget(start), null)
  assert.equal(applyFunction('1')(start), false)
  const blocked = run(start, tableCommand('row-remove'))
  assert.equal(blocked.doc, start.doc)
  assert.match(tableFeedback(blocked)!.message, /関数セル/)
  const next = run(select(start, 'ageCell000A'), applyFunction('2'))
  assert.equal(run(next, setTableHeader('first_column')).doc, next.doc)
  const body = fixture()
  assert.throws(() => bodyToDoc({ ...body, schema_version: 9 }))
  tablesIn(body)[1].header.settings.header_position = 'first_row'
  assert.throws(() => bodyToDoc(body))
})

test('typing in a mixed rectangle is harmless and collapsing it selects the formula atom', () => {
  const start = select(createEditorState(fixture()), 'ageCell000A')
  const range = run(start, extendCellRange(0, 1))
  assert.equal(range.tr.insertText('changed').doc, start.doc)
  assert.equal(range.tr.deleteSelection().doc, start.doc)
  let next = range
  const view = { state: range, dispatch: tr => { next = range.apply(tr) } } as EditorView
  assert.equal(moveTableArrow(view, 'right'), true)
  assert.ok(next.selection instanceof NodeSelection)
  assert.equal(functionTarget(next)?.cell.attrs.key, 'doubled000A')
})

test('range paste is atomic, keeps owner keys, clears other functions and can be undone', () => {
  const start = select(createEditorState(fixture()), 'copied0000A')
  const range = run(start, extendCellRange(0, 1))
  const tr = replaceSelectedFunctions(range, new Slice(Fragment.from(schema.text('=1+2')), 0, 0))
  assert.ok(tr)
  const pasted = range.apply(tr)
  const row = tablesIn(docToBody(pasted.doc))[1].body.rows[0].cols
  assert.deepEqual(row[1], { type: 'table_cell', key: 'copied0000A', colspan: 2, children: [] })
  assert.deepEqual(row[2], { type: 'dummy', count: 1 })
  assert.equal(row[3].type, 'table_cell')
  assert.equal(row[3].key, 'display000A')
  assert.equal(inlineLabel(row[3].children), '=1+2')
  assert.equal(selectedTable(pasted)?.slot?.cell.attrs.key, 'display000A')
  assert.ok(run(pasted, undo).doc.eq(start.doc))
})

test('clipboard projects computed values and never accepts an active formula from a slice', () => {
  const state = select(createEditorState(fixture()), 'doubled000A')
  const view = { state } as EditorView
  displayedFunctions.set(view, { doc: state.doc, results: { doubled000A: { kind: 'number', text: '48' } } })
  const single = state.selection.content()
  assert.equal(canCopyFunctions(single, view), true)
  assert.equal(copyFunctionValues(single, view).content.firstChild?.textContent, '48')
  assert.equal(normalizeTableSlice(single), rejectedTableSlice)
  const selection = run(state, extendCellRange(0, -1)).selection
  const rectangle = selection.content()
  assert.equal(normalizeTableSlice(rectangle), rejectedTableSlice)
  const copied = copyFunctionValues(rectangle, view)
  assert.equal(copied.content.firstChild?.textContent, '2448')
  assert.doesNotMatch(JSON.stringify(copied.toJSON()), /function_cell|formula|cell_offset/)
  assert.notEqual(normalizeTableSlice(copied), rejectedTableSlice)
  const stale = { state: run(state, applyFunction('1')) } as EditorView
  displayedFunctions.set(stale, displayedFunctions.get(view)!)
  assert.equal(canCopyFunctions(single, stale), false)
  assert.equal(canCopyFunctions(rectangle, stale), false)
  assert.equal(copyFunctionValues(single, stale).size, 0)
})

test('the picker generates zero-based names, headers, offsets and permanent table keys with escaped text', () => {
  const [people, other] = tablesIn(fixture())
  const header = people.body.rows[0].cols[0]
  assert.equal(header.type, 'table_cell')
  header.children = [{ type: 'text', key: newKey(), text: '年"齢\n\\' }]
  const grid = layoutTableRows(people.body.rows, 'first_row')
  const current = { tableKey: people.header.metadata.key, slot: { row: 1, col: 1 } }
  const age = grid.at(1, 0)!
  assert.deepEqual(dataPoint(people.header, age), { row: 0, col: 0 })
  assert.equal(referenceExpression(people.header, grid, age, current, 'name', 'number'),
    'cell_ref(self, 0, ' + JSON.stringify('年"齢\n\\') + ').number()')
  assert.equal(referenceExpression(people.header, grid, age, current, 'offset', 'text'), 'cell_offset(0, -1).text()')
  assert.equal(referenceExpression(people.header, grid, grid.at(0, 0)!, current, 'index', 'text'),
    'column_header(self, 0).text()')
  const grid2 = layoutTableRows(other.body.rows, 'first_column')
  assert.equal(referenceExpression(other.header, grid2, grid2.at(0, 0)!, current, 'index', 'text'),
    'row_header(table("other00000A"), 0).text()')
  assert.equal(referenceExpression(other.header, grid2, grid2.at(0, 2)!, current, 'name', 'inner'),
    'cell_ref(table("other00000A"), "朝", 0).inner()')
})

test('diagnostic labels count graphemes and selection offsets use UTF-16', () => {
  assert.deepEqual(problemRange('"🌙月" + 1', { start: 10, end: 11 }), { start: 6, end: 7, character: 6 })
  assert.deepEqual(problemRange('"ば" + 1', { start: 9, end: 10 }), { start: 5, end: 6, character: 5 })
})

test('the picker disallows ambiguous names and still offers numeric coordinates', () => {
  const [people, other] = tablesIn(fixture())
  const current = { tableKey: people.header.metadata.key, slot: { row: 1, col: 1 } }
  const headers = people.body.rows[0].cols
  const a = headers[0], b = headers[1]
  assert.equal(a.type, 'table_cell')
  assert.equal(b.type, 'table_cell')
  b.children = [{ type: 'strong', key: newKey(), children: [{ type: 'text', key: newKey(), text: '年齢' }] }]
  const grid = layoutTableRows(people.body.rows, 'first_row')
  assert.equal(referenceExpression(people.header, grid, grid.at(1, 0)!, current, 'name', 'inner'), null)
  assert.equal(referenceExpression(people.header, grid, grid.at(1, 0)!, current, 'index', 'inner'), 'cell_ref(self, 0, 0).inner()')
  headers.splice(0, 2, { ...a, colspan: 2 }, { type: 'dummy', count: 1 })
  const merged = layoutTableRows(people.body.rows, 'first_row')
  assert.equal(referenceExpression(people.header, merged, merged.at(1, 0)!, current, 'name', 'text'), null)
  const row = other.body.rows[0]
  other.body.rows.push({ ...row, key: newKey() })
  const byColumn = layoutTableRows(other.body.rows, 'first_column')
  assert.equal(referenceExpression(other.header, byColumn, byColumn.at(0, 1)!, current, 'name', 'text'), null)
})
