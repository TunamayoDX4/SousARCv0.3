import assert from 'node:assert/strict'
import { test } from 'node:test'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { Fragment, Slice } from 'prosemirror-model'
import { NodeSelection, TextSelection, type Command, type Selection, type Transaction } from 'prosemirror-state'
import { Decoration, DecorationSet, type EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { confirmTableMerge, linkCommand, mergeTableCells, nextCell, selectedTable, setTableHeader, splitTableCell, tableCommand } from '../src/editor/commands.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { normalizeTableSlice, rejectedTableSlice } from '../src/editor/tableClipboard.ts'
import { clearTableFeedback, tableFeedback, tableFeedbackPlugin } from '../src/editor/tableFeedback.ts'
import { blankCell, cellStartSelection } from '../src/editor/tableCellContent.ts'
import { encodeTableRow, layoutTable } from '../src/reader/tableGrid.ts'
import { tableIndex } from '../src/editor/tableModel.ts'
import { extendCellRange, TableRangeSelection, tableSelectionPlugin } from '../src/editor/tableSelection.ts'
import type { BlockNode, EditableBody, HeaderPosition, TableCell } from '../src/reader/types.ts'

type Table = Extract<BlockNode<true>, { type: 'table' }>
function cell(text = '', rowspan = 1, colspan = 1): TableCell<true> {
  return { type: 'table_cell', key: newKey(), ...(rowspan > 1 && { rowspan }), ...(colspan > 1 && { colspan }),
    children: [{ type: 'paragraph', key: newKey(), children: text ? [{ type: 'text', key: newKey(), text }] : [] }] }
}
function table(position: HeaderPosition, ...rows: TableCell<true>[][]): Table {
  const grid = layoutTable(rows, cell => cell)
  return { type: 'table', header: { metadata: { key: newKey(), display_name: '表題', id: 'table_' + newKey(), description: '説明' },
    settings: position === 'none' ? {} : { header_position: position } },
    body: { rows: grid.byRow.map(slots => ({ type: 'table_row', key: newKey(),
      cols: encodeTableRow<TableCell<true>, true>(slots, grid.width, slot => slot.cell) })) } }
}
function realRows(table: Table) {
  return table.body.rows.map(row => ({ key: row.key, children: row.cols.filter((cell): cell is TableCell<true> => cell.type === 'table_cell') }))
}
function edit(source: Table, ...extra: BlockNode<true>[]) {
  const initial: EditableBody = { schema_version: 9, 'doc-root': { type: 'section', anchor: newKey(), heading: { level: 1, title: '本文' },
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
    return t.pos + t.offsets.get(slot)! + 2
  }
  return {
    at, dispatch, get state() { return state }, get body() { return docToBody(state.doc) },
    get table() { return docToBody(state.doc)['doc-root'].children[0] as Table },
    get feedback() { return tableFeedback(state) }, get index() { return tableAt() },
    run(command: Command) { assert.equal(command(state, dispatch), true) },
    pointer(selection: Selection) { dispatch(state.tr.setSelection(selection).setMeta('pointer', true)) },
    cursor(r: number, c: number, index = 0) { dispatch(state.tr.setSelection(TextSelection.create(state.doc, at(r, c, index)))) },
    checkCursor(r: number, c: number) {
      assert.ok(state.selection instanceof TextSelection && state.selection.empty)
      assert.equal(state.selection.head, at(r, c))
    },
    range(ar: number, ac: number, br: number, bc: number) {
      const sel = TableRangeSelection.between(state.doc.resolve(at(ar, ac)), state.doc.resolve(at(br, bc)))
      assert.ok(sel)
      dispatch(state.tr.setSelection(sel))
    },
    selectTable() { dispatch(state.tr.setSelection(NodeSelection.create(state.doc, tableAt().pos))) },
    type(value: string) { dispatch(state.tr.insertText(value)) },
  }
}

test('cell membership follows the painted rectangle in either direction and stays in its own table', () => {
  const source = table('none',
    [cell('A1'), cell('B1'), cell('C1'), cell('D1')],
    [cell('A2', 1, 2), cell('C2'), cell('D2')],
    [cell('A3'), cell('B3'), cell('C3'), cell('D3')])
  const e = edit(source, table('none', [cell('second')]))
  for (const reversed of [false, true]) {
    if (reversed) e.range(2, 1, 0, 2)
    else e.range(0, 2, 2, 1)
    const { selection, doc } = e.state
    assert.ok(selection instanceof TableRangeSelection)
    const inside = (row: number, col: number, index = 0) =>
      selection.containsCell(doc.resolve(e.at(row, col, index)))
    assert.ok(inside(0, 1) && inside(0, 2) && inside(1, 2) && inside(2, 1) && inside(2, 2))
    assert.ok(inside(1, 0), 'the merged cell intersects column B')
    assert.ok(!inside(0, 3) && !inside(1, 3) && !inside(2, 0) && !inside(0, 0, 1))
    assert.equal(selection.containsCell(doc.resolve(1)), false)
    assert.equal(selection.content().size, 0, 'partial overlaps still cannot be copied')
  }
})

test('link changes use each painted owner once and refresh the rectangle after edits and undo', () => {
  const e = edit(table('none',
    [cell('A1'), cell('B1'), cell('C1'), cell('D1')],
    [cell('A2', 1, 2), cell('C2'), cell('D2')],
    [cell('A3'), cell('B3'), cell('C3'), cell('D3')]))
  e.range(2, 1, 0, 2)
  const before = e.body
  const initial = e.state.selection
  const oldPoint = e.state.doc.resolve(e.at(1, 0))
  e.run(linkCommand('https://example.com/merged'))
  const linked = e.index.owners.filter(slot => slot.cell.firstChild?.firstChild?.marks.some(mark => mark.type === schema.marks.link))
  assert.deepEqual(linked.map(slot => slot.cell.textContent), ['B1', 'C1', 'A2', 'C2', 'B3', 'C3'])
  const { selection, doc } = e.state
  assert.ok(selection instanceof TableRangeSelection && selection.eq(initial))
  assert.ok(selection.containsCell(doc.resolve(e.at(1, 0))))
  assert.equal(selection.containsCell(oldPoint), false)
  assert.equal(selection.content().size, 0)
  e.run(undo)
  assert.deepEqual(e.body, before)
  assert.ok(e.state.selection instanceof TableRangeSelection && e.state.selection.containsCell(e.state.doc.resolve(e.at(1, 0))))
})

// Three 100px cells, with the last initially clipped by the table scroller.
function pointerView() {
  const e = edit(table('none', [cell('abc'), cell('def'), cell()]))
  let frame: FrameRequestCallback | undefined
  const win = Object.assign(new EventTarget(), {
    requestAnimationFrame(callback: FrameRequestCallback) { frame = callback; return 1 },
    cancelAnimationFrame() { frame = undefined },
  })
  const reader = { clientLeft: 0, clientWidth: 200, scrollLeft: 0, getBoundingClientRect: () => ({ left: 0 }) }
  const row = { getBoundingClientRect: () => ({ left: -reader.scrollLeft, right: 300 - reader.scrollLeft, top: 0, bottom: 40 }) }
  const cells = [0, 1, 2].map(col => ({ col, closest: (name: string) => name === 'table' ? { rows: [row] } : reader }))
  const root = Object.assign(new EventTarget(), {
    defaultView: win, documentElement: { clientWidth: 800, clientHeight: 600 },
    elementFromPoint: (x: number) => ({ closest: () => cells[Math.floor((x + reader.scrollLeft) / 100)] }),
  })
  const dom = Object.assign(new EventTarget(), {
    ownerDocument: root, contains: () => true, closest: () => null,
    clientTop: 0, clientHeight: 100, scrollTop: 0, getBoundingClientRect: () => ({ top: 0 }),
  })
  const view = {
    dom, root, editable: true, focus() {}, get state() { return e.state }, dispatch: e.dispatch,
    posAtDOM: ({ col }: { col: number }) => e.at(0, col),
    posAtCoords: ({ left }: { left: number }) => {
      const x = left + reader.scrollLeft
      return { pos: e.at(0, Math.floor(x / 100)) + Math.floor(x % 100 / 25) }
    },
  } as unknown as EditorView
  const plugin = e.state.plugins.find(p => p.props.handleDOMEvents?.pointerdown)!
  const hooks = plugin.spec.view!(view)
  function pointer(type: string, x: number, props: Partial<PointerEvent> = {}) {
    const event = Object.assign(new Event(type, { cancelable: true }), {
      pointerId: 1, pointerType: 'mouse', isPrimary: true, button: 0, buttons: type === 'pointerup' ? 0 : 1,
      clientX: x, clientY: 10,
    }, props) as PointerEvent
    root.dispatchEvent(event)
    if (type === 'pointerdown') plugin.props.handleDOMEvents!.pointerdown!.call(plugin, view, event)
    return event.defaultPrevented
  }
  return { e, pointer, root, dom, win, hooks, view, get frame() { return frame } }
}

test('only an unmodified primary mouse press in an editable cell starts a gesture', () => {
  const { e, pointer, view } = pointerView()
  const before = e.state
  for (const props of [{ shiftKey: true }, { ctrlKey: true }, { metaKey: true }, { altKey: true },
    { button: 2 }, { isPrimary: false }, { pointerType: 'touch' }, { pointerType: 'pen' }]) {
    assert.equal(pointer('pointerdown', 99, props), false)
  }
  assert.equal(pointer('pointerdown', 400), false)
  Object.assign(view, { editable: false })
  assert.equal(pointer('pointerdown', 99), false)
  Object.assign(view, { editable: true, composing: true })
  assert.equal(pointer('pointerdown', 99), false)
  assert.equal(e.state, before)
})

test('pointerup alone can cross a cell boundary or select text from the fixed anchor', () => {
  const { e, pointer } = pointerView()
  const { doc } = e.state
  assert.equal(pointer('pointerdown', 99), true)
  pointer('pointerup', 30, { pointerId: 2 })
  pointer('pointerup', 101)
  assert.ok(e.state.selection instanceof TableRangeSelection)
  assert.equal(e.state.selection.anchor, e.at(0, 0) + 3)
  assert.equal(e.state.selection.head, e.at(0, 1))
  const range = e.state.selection
  pointer('pointerdown', 23)
  pointer('pointermove', 28)
  pointer('pointerup', 23)
  assert.ok(e.state.selection.eq(range))
  pointer('pointerdown', 23)
  pointer('pointerup', 27)
  e.checkCursor(0, 0)
  pointer('pointerdown', 78)
  pointer('pointermove', 155)
  pointer('pointerup', 30)
  assert.ok(e.state.selection.eq(TextSelection.create(doc, e.at(0, 0) + 3, e.at(0, 0) + 1)))
  assert.equal(e.state.doc, doc)
  assert.equal(undoDepth(e.state), 0)
})

test('a stationary pointer selects newly exposed cells until release', () => {
  const p = pointerView()
  p.pointer('pointerdown', 10)
  p.pointer('pointermove', 350)
  assert.equal(p.e.state.selection.ranges.length, 2)
  p.frame!(0)
  assert.equal(p.e.state.selection.ranges.length, 3)
  p.pointer('pointerup', 350)
  assert.equal(p.frame, undefined)
})

test('cancelling a gesture stops edge scrolling and ignores a late release', () => {
  for (const end of ['pointercancel', 'pointerdown', 'buttons', 'Escape', 'blur', 'window', 'edit', 'destroy']) {
    const p = pointerView()
    p.pointer('pointerdown', 10)
    p.pointer('pointermove', 350)
    assert.ok(p.frame)
    if (end === 'destroy') p.hooks.destroy?.()
    else if (end === 'edit') {
      const previous = p.e.state
      p.e.dispatch(previous.tr.insertText('new', p.e.at(0, 0)))
      p.hooks.update?.(p.view, previous)
    } else if (end === 'blur') p.dom.dispatchEvent(new Event('blur'))
    else if (end === 'window') p.win.dispatchEvent(new Event('blur'))
    else if (end === 'Escape') p.root.dispatchEvent(Object.assign(new Event('keydown'), { key: 'Escape' }))
    else if (end === 'buttons') p.pointer('pointermove', 20, { buttons: 0 })
    else p.pointer(end, 20, { shiftKey: true })
    assert.equal(p.frame, undefined, end)
    const selection = p.e.state.selection
    p.pointer('pointerup', 20)
    assert.ok(p.e.state.selection.eq(selection), end)
  }
})

function dragView(e: ReturnType<typeof edit>) {
  const root = Object.assign(new EventTarget(), { defaultView: new EventTarget() })
  const dom = Object.assign(new EventTarget(), { ownerDocument: root })
  const view = { get state() { return e.state }, dispatch: e.dispatch, root, dom } as unknown as EditorView
  const plugin = e.state.plugins.find(p => p.props.handleDOMEvents?.dragstart)
  assert.ok(plugin)
  const hooks = plugin.spec.view?.(view)
  return {
    root, dom,
    start(modifiers: Partial<DragEvent> = {}) {
      const event = Object.assign(new Event('dragstart', { bubbles: true, cancelable: true }), modifiers) as DragEvent
      const handled = plugin.props.handleDOMEvents!.dragstart!.call(plugin, view, event)
      return { handled: handled ?? false, prevented: event.defaultPrevented }
    },
    destroy() { hooks?.destroy?.() },
  }
}

for (const partial of [false, true]) {
  const range = partial ? 'a partial overlap with a merged cell' : 'a reversed cell range'
  test(`dragstart cancels moves and copies of ${range}`, () => {
    const e = edit(table('none', [cell('A'), cell('B', 2), cell('C')], [cell('D'), cell('E')]))
    const drag = dragView(e)
    if (partial) e.range(0, 0, 0, 2)
    else e.range(1, 2, 0, 0)
    const { doc, selection } = e.state
    assert.equal(selection.content().size === 0, partial)
    for (const modifiers of [{}, { ctrlKey: true }, { altKey: true }, { metaKey: true }, { shiftKey: true }]) {
      assert.deepEqual(drag.start(modifiers), { handled: true, prevented: true }, JSON.stringify(modifiers))
      drag.root.dispatchEvent(new Event('mouseup'))
      assert.equal(e.state.doc, doc)
      assert.ok(e.state.selection.eq(selection))
    }
  })
}

test('dragstart leaves a caret, cell text and whole-table node selections to the editor', () => {
  const e = edit(table('none', [cell('ABC'), cell('D')]))
  const drag = dragView(e)
  const { doc } = e.state
  const pos = e.at(0, 0)
  const text = TextSelection.create(doc, pos, pos + 2)
  for (const selection of [TextSelection.create(doc, pos), text, NodeSelection.create(doc, e.index.pos)]) {
    e.dispatch(e.state.tr.setSelection(selection))
    assert.deepEqual(drag.start(), { handled: false, prevented: false })
    assert.ok(e.state.selection.eq(selection))
    e.pointer(TextSelection.create(e.state.doc, e.at(0, 1)))
    e.checkCursor(0, 1)
  }
})

test('a cancelled drag keeps its range direction through the editor mouseup and immediately allows a new click', () => {
  const e = edit(table('none', [cell('A'), cell('B'), cell('C')]))
  const drag = dragView(e)
  const outside = e.state.selection
  e.range(0, 0, 0, 2)
  const forward = e.state.selection
  const reverse = TableRangeSelection.between(forward.$head, forward.$anchor)!
  e.pointer(reverse)
  assert.ok(e.state.selection.eq(reverse))
  // ProseMirror registers its root mouseup listener on mousedown, before dragstart.
  drag.root.addEventListener('mouseup', () => e.pointer(outside), { once: true })
  drag.start()
  e.pointer(forward)
  assert.ok(e.state.selection.eq(reverse))
  drag.root.dispatchEvent(new Event('mouseup'))
  assert.ok(e.state.selection.eq(reverse))
  e.pointer(outside)
  assert.ok(e.state.selection.eq(outside))
})

for (const end of ['blur', 'editor blur', 'pointercancel', 'pointerdown', 'mousedown', 'destroy'] as const) {
  test(`a cancelled drag stops filtering pointer selections on ${end} even without mouseup`, () => {
    const e = edit(table('none', [cell('A'), cell('B')]))
    const drag = dragView(e)
    e.range(0, 0, 0, 1)
    const cursor = TextSelection.create(e.state.doc, e.at(0, 0))
    drag.start()
    const pointer = e.state.tr.setSelection(cursor).setMeta('pointer', true)
    assert.equal(e.state.applyTransaction(pointer).transactions.length, 0)
    const canSelect = () => drag.root.dispatchEvent(new Event('selectstart', { cancelable: true }))
    assert.equal(canSelect(), false)
    if (end === 'destroy') drag.destroy()
    else if (end === 'blur') drag.root.defaultView.dispatchEvent(new Event('blur'))
    else if (end === 'editor blur') drag.dom.dispatchEvent(new Event('blur'))
    else drag.root.dispatchEvent(new Event(end))
    assert.equal(canSelect(), true)
    e.pointer(cursor)
    e.checkCursor(0, 0)
  })
}

test('a cancelled drag does not filter pointer selections in another editor', () => {
  const source = table('none', [cell('A'), cell('B')])
  const a = edit(source), b = edit(source)
  const drag = dragView(a)
  a.range(0, 0, 0, 1)
  b.range(0, 0, 0, 1)
  drag.start()
  b.pointer(TextSelection.create(b.state.doc, b.at(0, 0)))
  b.checkCursor(0, 0)
  a.pointer(TextSelection.create(a.state.doc, a.at(0, 0)))
  assert.ok(a.state.selection instanceof TableRangeSelection)
  drag.destroy()
})

test('a cancelled drag still allows keyboard selection, metadata and document edits with a pointer selection', () => {
  const e = edit(table('none', [cell('A'), cell('B'), cell('C')]))
  const drag = dragView(e)
  e.range(0, 0, 0, 1)
  drag.start()
  const meta = e.state.tr.setMeta('pointer', true)
  assert.ok(e.state.applyTransaction(meta).transactions.includes(meta))
  e.run(extendCellRange(0, 1))
  assert.equal(e.state.selection.head, e.at(0, 2))
  const pos = e.at(0, 0)
  const tr = e.state.tr.insertText('!', pos)
  e.dispatch(tr.setSelection(TextSelection.create(tr.doc, pos + 1)).setMeta('pointer', true))
  assert.equal(e.state.selection.$head.parent.textContent, '!A')
  assert.equal(e.state.selection.head, pos + 1)
  drag.destroy()
})

test('the active decoration follows text selections within one cell and yields to a table range', () => {
  const e = edit(table('first_row', [cell('見出し', 1, 2)], [cell(), cell('値')]))
  const { pos, grid, offsets } = e.index
  function marks() {
    const set = tableSelectionPlugin.props.decorations!.call(tableSelectionPlugin, e.state)
    return set instanceof DecorationSet ? set.find() : []
  }
  function mark(row: number, col: number, name: string) {
    const slot = grid.at(row, col)!
    const at = pos + offsets.get(slot)!
    return Decoration.node(at, at + slot.cell.nodeSize, { class: name })
  }
  assert.deepEqual(marks(), [])
  e.cursor(0, 1)
  const header = mark(0, 0, 'table-cell-active')
  assert.deepEqual(marks(), [header])
  e.dispatch(e.state.tr.setSelection(TextSelection.create(e.state.doc, header.to - 2, header.from + 2)))
  assert.deepEqual(marks(), [header])
  e.cursor(1, 0)
  assert.deepEqual(marks(), [mark(1, 0, 'table-cell-active')])
  e.range(1, 0, 1, 1)
  assert.deepEqual(marks(), [mark(1, 0, 'table-cell-selected'), mark(1, 1, 'table-cell-selected')])
  e.selectTable()
  assert.deepEqual(marks(), [])
})

test('v9 stores each owner once, including fully covered rows, and Tab visits logical representatives', () => {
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
  assert.deepEqual(realRows(e.table).map(r => r.children), [[{ ...realRows(original)[0].children[0], rowspan: 2, colspan: 2 }], []])
  const merged = e.table
  assert.deepEqual(merged.body.rows.map(row => row.cols.filter(c => c.type === 'dummy')), [[{ type: 'dummy', count: 1 }], [{ type: 'dummy', count: 2 }]])
  e.type('新')
  e.run(undo)
  assert.deepEqual(e.table, merged)
  e.run(undo)
  assert.deepEqual(e.table, original)
  assert.ok(e.state.selection instanceof TableRangeSelection)
  e.run(redo)
  e.run(splitTableCell)
  const split = e.table
  assert.deepEqual(realRows(split)[0].children[0], realRows(original)[0].children[0])
  assert.deepEqual(realRows(split).map(row => row.key), realRows(original).map(row => row.key))
  assert.equal(new Set(realRows(split).flatMap(row => row.children.map(c => c.key))).size, 4)
  assert.ok(realRows(split)[1].children.every(c => c.children.length === 1 && c.children[0].type === 'paragraph' && !c.children[0].children.length))
  assert.notEqual(realRows(split)[1].children[1].key, realRows(original)[1].children[1].key)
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
  assert.deepEqual(realRows(e.table)[1].children[0], { type: 'table_cell', key: realRows(original)[1].children[0].key,
    children: realRows(original)[1].children[0].children })
  assert.equal(e.index.grid.at(1, 0)?.cell.type, schema.nodes.table_header)
  assert.equal(e.index.grid.at(1, 1)?.cell.type, schema.nodes.table_cell)
  assert.ok(realRows(e.table)[1].children[1].children.every(block => block.type === 'paragraph' && !block.children.length))
  e.run(undo)
  assert.deepEqual(e.table, beforeDirection)
  e.run(undo)
  assert.deepEqual(e.table, original)
  e.run(setTableHeader('none'))
  assert.deepEqual(e.table, { ...original, header: { ...original.header, settings: {} } })
})

for (const action of ['row-add', 'col-add'] as const) {
  test(`${action} adds outside a merged cell and selects the new line without extending the owner`, () => {
    const original = table('none', [cell('残す', 2, 2), cell('右')], [cell('右下')], [cell('下'), cell(), cell()])
    const e = edit(original)
    e.cursor(1, 1)
    e.run(tableCommand(action))
    assert.deepEqual(realRows(e.table)[0].children[0], realRows(original)[0].children[0])
    assert.equal(e.index.grid.height, action === 'row-add' ? 4 : 3)
    assert.equal(e.index.grid.width, action === 'col-add' ? 4 : 3)
    e.checkCursor(action === 'row-add' ? 2 : 0, action === 'col-add' ? 2 : 0)
    assert.equal(undoDepth(e.state), 1)
    e.run(undo)
    assert.deepEqual(e.table, original)
  })

  test(`${action} uses the far edge and aligns the cursor with the top left in either direction`, () => {
    const original = table('first_row', [cell(), cell(), cell(), cell()],
      [cell(), cell('左上'), cell('', 1, 2)], [cell(), cell(), cell('右下', 1, 2)])
    const e = edit(original)
    for (const reverse of [false, true]) {
      if (reverse) e.range(2, 2, 1, 1)
      else e.range(1, 1, 2, 2)
      const selection = e.state.selection
      e.run(tableCommand(action))
      e.checkCursor(action === 'row-add' ? 3 : 1, action === 'col-add' ? 4 : 1)
      assert.equal(e.index.grid.at(2, 3)!.cell.textContent, '右下')
      assert.equal(undoDepth(e.state), 1)
      e.run(undo)
      assert.deepEqual(e.table, original)
      assert.ok(e.state.selection.eq(selection))
    }
  })

  test(`${action} handles a crossing merge with a warning and leaves the document, selection and undo intact`, () => {
    const original = action === 'row-add'
      ? table('none', [cell(), cell('縦', 2)], [cell()])
      : table('none', [cell(), cell()], [cell('横', 1, 2)])
    const e = edit(original)
    e.cursor(0, 0)
    e.type('編集')
    const { doc, selection } = e.state
    const { pos, offsets, grid } = e.index
    const owner = grid.at(1, 1)!
    assert.equal(tableCommand(action)(e.state), true)
    assert.equal(tableFeedback(e.state), null)
    e.run(tableCommand(action))
    assert.equal(e.feedback?.kind, 'warning')
    const marks = tableFeedbackPlugin.props.decorations!.call(tableFeedbackPlugin, e.state)
    assert.ok(marks instanceof DecorationSet)
    assert.deepEqual(marks.find().map(mark => mark.from), [pos + offsets.get(owner)!])
    assert.equal(e.state.doc, doc)
    assert.equal(e.state.selection, selection)
    assert.equal(undoDepth(e.state), 1)
    e.run(undo)
    assert.deepEqual(e.table, original)
  })
}

test('deleting both origin lines transfers the keyed representative', () => {
  const original = table('none', [cell('残す', 2, 2), cell('右')], [cell('右下')], [cell('下'), cell(), cell()])
  const e = edit(original)
  e.cursor(0, 0)
  e.run(tableCommand('row-remove'))
  const { key, children } = realRows(original)[0].children[0]
  const owner = { type: 'table_cell', key, children }
  assert.equal(realRows(e.table)[0].key, realRows(original)[1].key)
  assert.deepEqual(realRows(e.table)[0].children[0], { ...owner, colspan: 2 })
  e.run(tableCommand('col-remove'))
  assert.deepEqual(realRows(e.table)[0].children, [owner, realRows(original)[1].children[0]])
  assert.deepEqual(realRows(e.table)[1].children, realRows(original)[2].children.slice(1))
  e.run(undo); e.run(undo)
  assert.deepEqual(e.table, original)
})

test('adding from the caption or a node selection retains the original first-line fallback', () => {
  const original = table('none', [cell('A'), cell('B')], [cell('C'), cell('D')])
  const e = edit(original)
  e.cursor(1, 1)
  e.run(tableCommand('caption'))
  e.run(tableCommand('row-add'))
  e.checkCursor(1, 0)
  assert.equal(realRows(e.table)[2].key, realRows(original)[1].key)
  e.run(undo)
  e.selectTable()
  e.run(tableCommand('col-add'))
  e.checkCursor(0, 1)
  assert.deepEqual(realRows(e.table)[0].children[2], realRows(original)[0].children[1])
})

test('the first-line fallback never expands a merged cell through a ribbon addition', () => {
  const original = table('none', [cell('A', 2, 2), cell('B')], [cell('C')])
  const e = edit(original)
  e.cursor(0, 0)
  e.run(tableCommand('caption'))
  e.run(tableCommand('row-add'))
  assert.equal(e.feedback?.kind, 'warning')
  assert.deepEqual(e.table, original)
  e.selectTable()
  e.run(tableCommand('col-add'))
  assert.match(e.feedback!.message, /追加位置/)
  assert.deepEqual(e.table, original)
  assert.equal(undoDepth(e.state), 0)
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
    assert.equal(promoted.cell.attrs.key, realRows(original)[axis === 'row' ? 1 : 0].children[axis === 'row' ? 0 : 1].key)
    e.run(undo)
    assert.deepEqual(e.table, original)
  }
})

test('zero-width tables remain editable after the last column or row is removed', () => {
  const e = edit(table('none', [cell()], [cell()]))
  e.cursor(0, 0)
  e.run(tableCommand('col-remove'))
  assert.deepEqual(realRows(e.table).map(row => row.children), [[], []])
  e.run(tableCommand('row-add'))
  assert.deepEqual(realRows(e.table).map(row => row.children), [[], [], []])
  e.run(tableCommand('col-add'))
  assert.deepEqual(realRows(e.table).map(row => row.children.length), [1, 1, 1])
  e.run(tableCommand('row-remove')); e.run(tableCommand('row-remove')); e.run(tableCommand('row-remove'))
  assert.equal(realRows(e.table).length, 0)
  e.run(tableCommand('col-add'))
  assert.deepEqual(realRows(e.table).map(row => row.children.length), [1])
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
  assert.equal(wide.index.grid.width, 1002)
  assert.equal(wide.index.grid.at(0, 0)!.colspan, 1000)
  wide.checkCursor(0, 1000)
  const many = edit(table('none', Array.from({ length: 66 }, () => cell('', 2, 1000)), []))
  many.cursor(0, 0)
  many.run(setTableHeader('first_row'))
  assert.equal(many.feedback?.kind, 'warning')
  assert.equal(many.table.header.settings.header_position, undefined)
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
  const raw = external([row(n.table_header.create({ rowspan: 2 }, n.paragraph.create()), blankCell()), row(blankCell())])
  const normalized = normalizeTableSlice(wrap(raw))
  assert.equal(normalized.content.firstChild!.attrs.headerPosition, 'first_column')
  assert.equal(normalized.content.firstChild!.lastChild!.child(0).child(0).attrs.scope, 'row')
  const original = table('none', [cell('残す')])
  const e = edit(original)
  e.selectTable()
  for (const invalid of [
    external([row(n.table_cell.create({ colspan: 1001 }, n.paragraph.create()))]),
    external([row(n.table_cell.create({ rowspan: 3 }, n.paragraph.create()))]),
    external([row(blankCell()), row()]),
    external([row(n.table_header.create({ rowspan: 2 }, n.paragraph.create()), n.table_header.create(null, n.paragraph.create())), row(blankCell())]),
  ]) {
    assert.equal(normalizeTableSlice(wrap(invalid)), rejectedTableSlice)
    e.dispatch(e.state.tr.replaceSelection(wrap(invalid)))
    assert.deepEqual(e.table, original)
  }
  assert.equal(normalizeTableSlice(new Slice(Fragment.from(raw), 1, 0)), rejectedTableSlice)
})

test('v9 roundtrips metadata, paragraphs and image-only cells, and moves to the image node', () => {
  const source = table('none', [cell('first'), cell(), cell('last')])
  const first = source.body.rows[0].cols[0] as TableCell<true>
  first.children.push({ type: 'paragraph', key: newKey(), children: [] })
  const images = source.body.rows[0].cols[1] as TableCell<true>
  images.children = [{ type: 'image', key: newKey(), image_key: '01234567-89ab-7cde-8fab-0123456789ab',
    viewer_enabled: true, alt: '', element_description: '' }]
  const e = edit(source)
  assert.deepEqual(e.table, source)
  assert.equal(e.body.schema_version, 9)
  assert.deepEqual(docToBody(bodyToDoc(e.body)), e.body)
  e.cursor(0, 0)
  e.run(nextCell(1))
  assert.ok(e.state.selection instanceof NodeSelection)
  assert.equal(e.state.selection.node.type, schema.nodes.image)
  assert.equal(selectedTable(e.state)?.col, 1)
  e.run(nextCell(1))
  e.checkCursor(0, 2)
  e.run(nextCell(-1))
  assert.ok(e.state.selection instanceof NodeSelection)
  // The image has no text but still requires confirmation before discarding it.
  const range = TableRangeSelection.between(e.state.doc.resolve(e.at(0, 0)),
    e.state.selection.$from)!
  e.dispatch(e.state.tr.setSelection(range))
  e.run(mergeTableCells)
  assert.equal(e.feedback?.kind, 'confirm')
  assert.deepEqual(e.table, source)
  e.run(confirmTableMerge)
  assert.deepEqual(e.table.header, source.header)
})

test('a copied table gets fresh node keys and loses only its conflicting table ID', () => {
  const source = table('first_row', [cell('original')])
  const e = edit(source)
  e.selectTable()
  const original = e.state.selection.content()
  const pos = e.index.pos
  e.dispatch(e.state.tr.insert(pos, original.content))
  const [copy, retained] = e.body['doc-root'].children as Table[]
  assert.deepEqual(retained, source)
  assert.equal(copy.header.metadata.id, undefined)
  assert.equal(copy.header.metadata.description, source.header.metadata.description)
  assert.equal(copy.header.metadata.display_name, source.header.metadata.display_name)
  assert.notEqual(copy.header.metadata.key, source.header.metadata.key)
  assert.notEqual(copy.body.rows[0].key, source.body.rows[0].key)
  const a = realRows(copy)[0].children[0], b = realRows(source)[0].children[0]
  assert.notEqual(a.key, b.key)
  assert.notEqual(a.children[0].key, b.children[0].key)
  assert.equal(e.body['doc-root'].children.length, 2)
})

test('a newly created paragraph-only cell selects its text start, and multiple empty paragraphs need no confirmation', () => {
  const source = table('none', [cell('keep'), cell()])
  const empty = source.body.rows[0].cols[1] as TableCell<true>
  empty.children.push({ type: 'paragraph', key: newKey(), children: [] })
  const e = edit(source)
  const second = e.index.grid.at(0, 1)!
  const sel = cellStartSelection(e.state.doc, e.index.pos + e.index.offsets.get(second)!)
  assert.ok(sel instanceof TextSelection)
  assert.equal(sel.head, e.at(0, 1))
  e.range(0, 0, 0, 1)
  e.run(mergeTableCells)
  assert.equal(e.feedback, null)
  assert.equal(e.index.owners.length, 1)
})
