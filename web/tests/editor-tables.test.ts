import assert from 'node:assert/strict'
import { test } from 'node:test'
import { redo, undo } from 'prosemirror-history'
import { Fragment, Slice } from 'prosemirror-model'
import { NodeSelection, TextSelection, type Command, type Transaction } from 'prosemirror-state'
import { docToBody } from '../src/editor/adapter.ts'
import { confirmTableMerge, mergeTableCells, nextCell, selectedTable, setTableHeader, splitTableCell, tableCommand } from '../src/editor/commands.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { normalizeTableSlice, rejectedTableSlice } from '../src/editor/tableClipboard.ts'
import { clearTableFeedback, tableFeedback } from '../src/editor/tableFeedback.ts'
import { tableIndex } from '../src/editor/tableModel.ts'
import { extendCellRange, TableRangeSelection } from '../src/editor/tableSelection.ts'
import type { BlockNode, EditableBody, HeaderPosition, TableCell } from '../src/reader/types.ts'

type Table = Extract<BlockNode<true>, { type: 'table' }>
function cell(text = '', rowspan = 1, colspan = 1): TableCell<true> {
  return { type: 'table_cell', key: newKey(), ...(rowspan > 1 && { rowspan }), ...(colspan > 1 && { colspan }),
    children: text ? [{ type: 'text', key: newKey(), text }] : [] }
}
function table(position: HeaderPosition, ...rows: TableCell<true>[][]): Table {
  return { type: 'table', anchor: newKey(), caption: '表題', header_position: position,
    children: rows.map(children => ({ type: 'table_row', key: newKey(), children })) }
}
function edit(source: Table, ...extra: BlockNode<true>[]) {
  const initial: EditableBody = { schema_version: 4, 'doc-root': { type: 'section', anchor: newKey(), heading: { level: 1, title: '本文' },
    children: [source, ...extra] } }
  let state = createEditorState(initial)
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  function tableAt(index = 0) {
    let pos = -1
    state.doc.descendants((node, offset) => { if (node.type === schema.nodes.table && index-- === 0) pos = offset })
    const node = state.doc.nodeAt(pos)!
    return { ...tableIndex(node), pos }
  }
  function at(row: number, col: number, index = 0) {
    const t = tableAt(index)
    const slot = t.grid.at(row, col)
    assert.ok(slot)
    return t.pos + t.offsets.get(slot)! + 1
  }
  return {
    dispatch, get state() { return state }, get body() { return docToBody(state.doc) },
    get table() { return docToBody(state.doc)['doc-root'].children[0] as Table },
    get feedback() { return tableFeedback(state) }, get index() { return tableAt() },
    run(command: Command) { assert.equal(command(state, dispatch), true) },
    cursor(r: number, c: number, index = 0) { dispatch(state.tr.setSelection(TextSelection.create(state.doc, at(r, c, index)))) },
    range(ar: number, ac: number, br: number, bc: number) {
      const sel = TableRangeSelection.between(state.doc.resolve(at(ar, ac)), state.doc.resolve(at(br, bc)))
      assert.ok(sel)
      dispatch(state.tr.setSelection(sel))
    },
    selectTable() { dispatch(state.tr.setSelection(NodeSelection.create(state.doc, tableAt().pos))) },
    type(value: string) { dispatch(state.tr.insertText(value)) },
  }
}

test('v4 stores each owner once, including fully covered rows, and Tab visits logical representatives', () => {
  const original = table('first_column', [cell('行', 2), cell('値', 3, 2)], [], [cell('次')])
  const e = edit(original)
  assert.deepEqual(e.table, original)
  e.cursor(1, 2)
  assert.equal(selectedTable(e.state)?.row, 0)
  assert.equal(selectedTable(e.state)?.col, 1)
  e.run(nextCell(1))
  assert.equal(e.state.selection.$head.parent.textContent, '次')
  assert.equal(nextCell(1)(e.state), false)
  e.run(nextCell(-1))
  assert.equal(e.state.selection.$head.parent.textContent, '値')
  assert.equal(e.index.grid.at(1, 0)?.cell.attrs.scope, 'row')
})

test('merge confirms only when another owner has content, preserves top-left in reverse selections, and is undoable', () => {
  const original = table('none', [cell('残す'), cell()], [cell(), cell('消える')])
  const e = edit(original)
  e.range(1, 1, 0, 0)
  e.run(mergeTableCells)
  assert.equal(e.feedback?.kind, 'confirm')
  assert.deepEqual(e.table, original)
  e.run(clearTableFeedback)
  assert.equal(confirmTableMerge(e.state), false)
  e.run(mergeTableCells)
  e.run(confirmTableMerge)
  assert.equal(e.feedback, null)
  assert.deepEqual(e.table.children.map(r => r.children), [[{ ...original.children[0].children[0], rowspan: 2, colspan: 2 }], []])
  const merged = e.table
  e.type('新')
  e.run(undo)
  assert.deepEqual(e.table, merged)
  e.run(undo)
  assert.deepEqual(e.table, original)
  assert.ok(e.state.selection instanceof TableRangeSelection)
  e.run(redo)
  e.run(splitTableCell)
  const split = e.table
  assert.deepEqual(split.children[0].children[0], original.children[0].children[0])
  assert.deepEqual(split.children.map(row => row.key), original.children.map(row => row.key))
  assert.equal(new Set(split.children.flatMap(row => row.children.map(c => c.key))).size, 4)
  assert.ok(split.children[1].children.every(c => c.children.length === 0))
  assert.notEqual(split.children[1].children[1].key, original.children[1].children[1].key)
  e.range(0, 0, 1, 1)
  e.run(mergeTableCells)
  assert.deepEqual(e.table, merged)
})

test('partial interior overlaps and mixed header/data selections leave the document intact', () => {
  const original = table('first_row', [cell('H'), cell('H'), cell('H')], [cell(), cell('', 2), cell()], [cell(), cell()])
  const e = edit(original)
  e.range(1, 0, 1, 2)
  e.run(mergeTableCells)
  assert.match(e.feedback!.message, /一部/)
  assert.deepEqual(e.table, original)
  e.range(0, 0, 1, 0)
  e.run(mergeTableCells)
  assert.match(e.feedback!.message, /本文/)
  assert.deepEqual(e.table, original)
})

test('header conflicts highlight offending headers and persist across unrelated edits until that table changes', () => {
  const original = table('first_row', [cell('見', 1, 2)], [cell('他', 1, 2)])
  const e = edit(original, table('none', [cell()]))
  e.cursor(1, 1)
  e.run(setTableHeader('first_column'))
  const warning = e.feedback
  assert.equal(warning?.kind, 'warning')
  assert.deepEqual(e.table, original)
  e.cursor(0, 0, 1)
  assert.equal(e.feedback, null)
  e.type('別表')
  e.cursor(0, 1)
  assert.deepEqual(e.feedback, warning)
  e.run(splitTableCell)
  assert.equal(e.feedback, null)
  const beforeDirection = e.table
  e.run(setTableHeader('first_column'))
  assert.deepEqual(e.table.children[1].children[0], { type: 'table_cell', key: original.children[1].children[0].key,
    children: original.children[1].children[0].children })
  assert.equal(e.index.grid.at(1, 0)?.cell.type, schema.nodes.table_header)
  assert.equal(e.index.grid.at(1, 1)?.cell.type, schema.nodes.table_cell)
  assert.deepEqual(e.table.children[1].children[1].children, [])
  e.run(undo)
  assert.deepEqual(e.table, beforeDirection)
  e.run(undo)
  assert.deepEqual(e.table, original)
  e.run(setTableHeader('none'))
  assert.deepEqual(e.table, { ...original, header_position: 'none' })
})

test('inserting through both axes extends spans and deleting both origin lines transfers the keyed representative', () => {
  const original = table('none', [cell('残す', 2, 2), cell('右')], [cell('右下')], [cell('下'), cell(), cell()])
  const e = edit(original)
  e.cursor(0, 0)
  e.run(tableCommand('row-add'))
  const withRow = e.table
  assert.equal(withRow.children[0].children[0].rowspan, 3)
  assert.equal(withRow.children[1].children.length, 1)
  e.run(tableCommand('col-add'))
  assert.equal(e.index.grid.width, 4)
  assert.equal(e.table.children[0].children[0].colspan, 3)
  e.run(tableCommand('row-remove'))
  e.run(tableCommand('col-remove'))
  assert.equal(e.table.children[0].key, withRow.children[1].key)
  assert.deepEqual(e.table.children[0].children[0], original.children[0].children[0])
  assert.deepEqual(e.table.children[1].children, original.children[1].children)
  e.run(undo); e.run(undo); e.run(undo); e.run(undo)
  assert.deepEqual(e.table, original)
})

test('deleting the header axis splits only promoted owners that would cross the boundary', () => {
  for (const axis of ['row', 'col'] as const) {
    const original = axis === 'row'
      ? table('first_row', [cell(), cell()], [cell('残す', 2), cell('そのまま')], [cell()])
      : table('first_column', [cell(), cell('残す', 1, 2)], [cell(), cell('そのまま'), cell()])
    const e = edit(original)
    e.cursor(0, 0)
    e.run(tableCommand(axis === 'row' ? 'row-remove' : 'col-remove'))
    const promoted = e.index.grid.at(0, 0)!
    assert.equal(promoted.cell.type, schema.nodes.table_header)
    assert.equal(promoted.cell.textContent, '残す')
    assert.equal(promoted.rowspan * promoted.colspan, 1)
    assert.equal(promoted.cell.attrs.key, original.children[axis === 'row' ? 1 : 0].children[axis === 'row' ? 0 : 1].key)
    e.run(undo)
    assert.deepEqual(e.table, original)
  }
})

test('zero-width tables remain editable after the last column or row is removed', () => {
  const e = edit(table('none', [cell()], [cell()]))
  e.cursor(0, 0)
  e.run(tableCommand('col-remove'))
  assert.deepEqual(e.table.children.map(row => row.children), [[], []])
  e.run(tableCommand('row-add'))
  assert.deepEqual(e.table.children.map(row => row.children), [[], [], []])
  e.run(tableCommand('col-add'))
  assert.deepEqual(e.table.children.map(row => row.children.length), [1, 1, 1])
  e.run(tableCommand('row-remove')); e.run(tableCommand('row-remove')); e.run(tableCommand('row-remove'))
  assert.equal(e.table.children.length, 0)
  e.run(tableCommand('col-add'))
  assert.deepEqual(e.table.children.map(row => row.children.length), [1])
})

test('oversized merges, line growth and bulk unmerge are rejected before expansion or confirmation', () => {
  const wide = edit(table('none', [cell('左', 1, 1000), cell('右')]))
  wide.cursor(0, 0)
  wide.run(extendCellRange(0, 1))
  wide.run(mergeTableCells)
  assert.equal(wide.feedback?.kind, 'warning')
  assert.equal(wide.index.owners.length, 2)
  wide.cursor(0, 0)
  wide.run(tableCommand('col-add'))
  assert.equal(wide.index.grid.width, 1001)
  const many = edit(table('none', Array.from({ length: 66 }, () => cell('', 2, 1000)), []))
  many.cursor(0, 0)
  many.run(setTableHeader('first_row'))
  assert.equal(many.feedback?.kind, 'warning')
  assert.equal(many.table.header_position, 'none')
  assert.equal(many.index.owners.length, 66)
  const singleRow = edit(table('none', Array.from({ length: 66 }, () => cell('', 1, 1000))))
  singleRow.cursor(0, 0)
  singleRow.run(tableCommand('row-add'))
  assert.equal(singleRow.feedback?.kind, 'warning')
  assert.equal(singleRow.index.grid.height, 1)
})

test('clipboard tables derive first-column headers from native cells, and malformed spans or open tables cannot erase content', () => {
  const n = schema.nodes
  const row = (...cells: ReturnType<typeof n.table_cell.create>[]) => n.table_row.create(null, cells)
  const external = (rows: ReturnType<typeof row>[]) => n.table.create({ headerPosition: null }, n.table_body.create(null, rows))
  const wrap = (node: ReturnType<typeof external>) => new Slice(Fragment.from(node), 0, 0)
  const raw = external([row(n.table_header.create({ rowspan: 2 }), n.table_cell.create()), row(n.table_cell.create())])
  const normalized = normalizeTableSlice(wrap(raw))
  assert.equal(normalized.content.firstChild!.attrs.headerPosition, 'first_column')
  assert.equal(normalized.content.firstChild!.lastChild!.child(0).child(0).attrs.scope, 'row')
  const original = table('none', [cell('残す')])
  const e = edit(original)
  e.selectTable()
  for (const invalid of [
    external([row(n.table_cell.create({ colspan: 1001 }))]),
    external([row(n.table_cell.create({ rowspan: 3 }))]),
    external([row(n.table_cell.create()), row()]),
    external([row(n.table_header.create({ rowspan: 2 }), n.table_header.create()), row(n.table_cell.create())]),
  ]) {
    assert.equal(normalizeTableSlice(wrap(invalid)), rejectedTableSlice)
    e.dispatch(e.state.tr.replaceSelection(wrap(invalid)))
    assert.deepEqual(e.table, original)
  }
  assert.equal(normalizeTableSlice(new Slice(Fragment.from(raw), 1, 0)), rejectedTableSlice)
})
