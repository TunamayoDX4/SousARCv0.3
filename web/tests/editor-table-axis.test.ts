import assert from 'node:assert/strict'
import { test } from 'node:test'
import { history, undo, undoDepth } from 'prosemirror-history'
import { Fragment, Slice, type Mark, type Node as PMNode } from 'prosemirror-model'
import { EditorState, NodeSelection, TextSelection, type Transaction } from 'prosemirror-state'
import { Decoration, DecorationSet, type EditorView } from 'prosemirror-view'
import { identityPlugin } from '../src/editor/identity.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { insertTableBand, tableAxisActions as actions } from '../src/editor/tableAxis.ts'
import { tableFeedback, tableFeedbackPlugin } from '../src/editor/tableFeedback.ts'
import { tableHoverPlugin } from '../src/editor/tableHover.ts'
import { makeTable, tableIndex } from '../src/editor/tableModel.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'
import type { HeaderPosition } from '../src/reader/types.ts'

const n = schema.nodes
function cell(text = '', rowspan = 1, colspan = 1, marks: Mark[] = []) {
  const content = text && schema.text(text, [...marks, schema.marks.text_key.create({ key: newKey() })])
  return n.table_cell.create({ key: newKey(), rowspan, colspan }, content || null)
}
function table(headerPosition: HeaderPosition, ...rows: PMNode[][]) {
  return makeTable(newKey(), headerPosition, n.caption.create(null, schema.text('表題')),
    rows.map(cells => n.table_row.create({ key: newKey() }, cells)), { tableId: 'id_' + newKey(), description: '表の説明' })
}
function editor(node: PMNode, ...extra: PMNode[]) {
  const heading = n.root_heading.create()
  const pos = 1 + heading.nodeSize
  const doc = n.doc.create(null, n.root_section.create({ anchor: newKey() }, [heading, node, ...extra]))
  let state = EditorState.create({ doc, plugins: [identityPlugin, tableFeedbackPlugin, history(), tableHoverPlugin] })
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  const view = { get state() { return state }, dispatch } as EditorView
  function point(r: number, c: number, tablePos = pos) {
    const index = tableIndex(state.doc.nodeAt(tablePos)!)
    return tablePos + index.offsets.get(index.grid.at(r, c)!)! + 1
  }
  function at(r: number, c: number, tablePos = pos) {
    const target = actions.target(state, point(r, c, tablePos))
    assert.ok(target)
    return target
  }
  return { view, at, pos, get node() { return state.doc.nodeAt(pos)! },
    range(ar: number, ac: number, br: number, bc: number) {
      const selection = TableRangeSelection.between(state.doc.resolve(point(ar, ac)), state.doc.resolve(point(br, bc)))
      assert.ok(selection)
      dispatch(state.tr.setSelection(selection))
      return selection
    },
    checkCursor(r: number, c: number, tablePos = pos) {
      assert.ok(state.selection instanceof TextSelection && state.selection.empty)
      assert.equal(state.selection.head, point(r, c, tablePos))
    },
    undo() { assert.ok(undo(state, dispatch)) } }
}
function textRows(node: PMNode) {
  return tableIndex(node).rows.map(row => row.children.map(c => c.textContent))
}

for (const axis of ['row', 'column'] as const) {
  for (const placement of ['before', 'after'] as const) {
    test(`${axis} ${placement} uses the whole rectangle for blank and pasted lines in either selection direction`, () => {
      const original = table('first_row', ...Array.from({ length: 4 }, (_, r) =>
        Array.from({ length: 6 }, (_, c) => cell(`${r},${c}`))))
      const e = editor(original)
      const row = axis === 'row' && placement === 'after' ? 3 : 1
      const col = axis === 'column' && placement === 'after' ? 5 : 2
      for (const reverse of [false, true]) {
        const selection = reverse ? e.range(2, 4, 1, 2) : e.range(1, 2, 2, 4)
        for (const pasted of [false, true]) {
          const target = e.at(reverse ? 1 : 2, 3)
          if (placement === 'after') target.placement = placement
          assert.ok(pasted ? insertTableBand(e.view, target, axis, table('none', [cell('X')])) :
            actions.insert(e.view, target, axis))
          const expected = textRows(original)
          const first = pasted ? 'X' : ''
          if (axis === 'row') expected.splice(row, 0, [first, '', '', '', '', ''])
          else expected.forEach((cells, i) => cells.splice(col, 0, i === 0 ? first : ''))
          assert.deepEqual(textRows(e.node), expected)
          e.checkCursor(row, col)
          assert.equal(undoDepth(e.view.state), 1)
          e.undo()
          assert.ok(e.node.eq(original))
          assert.ok(e.view.state.selection.eq(selection))
        }
      }
    })
  }

  test(`${axis} after a single merged cell can append at the table edge`, () => {
    const original = table('none', [cell('A'), cell('B'), cell('C')], [cell('D'), cell('E', 2, 2)], [cell('F')])
    const e = editor(original)
    const target = { ...e.at(2, 2), placement: 'after' as const }
    assert.ok(actions.insert(e.view, target, axis))
    const { grid } = tableIndex(e.node)
    assert.equal(grid.at(2, 2)!.cell, tableIndex(original).grid.at(1, 1)!.cell)
    e.checkCursor(axis === 'row' ? 3 : 1, axis === 'column' ? 3 : 1)
    e.undo()
    assert.ok(e.node.eq(original))
  })

  test(`${axis} warns on a merge crossing either edge for blank and pasted lines without changing history`, () => {
    const original = axis === 'row'
      ? table('none', [cell(), cell()], [cell(), cell('縦', 2)], [cell()], [cell(), cell()])
      : table('none', [cell(), cell(), cell(), cell()], [cell(), cell('横', 1, 2), cell()])
    const e = editor(original)
    const before = e.view.state.doc
    const index = tableIndex(original)
    for (const [placement, start, end] of [['before', 2, 3], ['after', 1, 0]] as const) {
      const selection = axis === 'row' ? e.range(start, 0, end, 0) : e.range(0, start, 0, end)
      const target = axis === 'row' ? e.at(end, 0) : e.at(0, end)
      if (placement === 'after') target.placement = placement
      for (const pasted of [undefined, table('none', [cell('X')])]) {
        assert.equal(insertTableBand(e.view, target, axis, pasted), false)
        assert.equal(tableFeedback(e.view.state)?.kind, 'warning')
        const marks = tableFeedbackPlugin.props.decorations!.call(tableFeedbackPlugin, e.view.state)!
        assert.ok(marks instanceof DecorationSet)
        assert.deepEqual(marks.find().map(mark => mark.from), [e.pos + index.offsets.get(index.grid.at(1, 1)!)!])
        assert.equal(e.view.state.doc, before)
        assert.equal(e.view.state.selection, selection)
        assert.equal(undoDepth(e.view.state), 0)
      }
    }
  })
}

test('a saved target outside the rectangle or in another table uses only the targeted cell', () => {
  const original = table('none', [cell(), cell(), cell()], [cell(), cell(), cell()], [cell(), cell(), cell()])
  const other = table('none', [cell('X'), cell('Y')], [cell(), cell()])
  const e = editor(original, other)
  e.range(0, 0, 1, 1)
  assert.ok(actions.insert(e.view, { ...e.at(2, 2), placement: 'after' }, 'row'))
  e.checkCursor(3, 2)
  e.undo()
  const second = e.pos + original.nodeSize
  assert.ok(actions.insert(e.view, { ...e.at(0, 0, second), placement: 'after' }, 'column'))
  assert.ok(e.node.eq(original))
  assert.deepEqual(textRows(e.view.state.doc.nodeAt(second)!), [['X', '', 'Y'], ['', '', '']])
  e.checkCursor(0, 1, second)
})

test('row copy and insert before the clicked row preserve marks and horizontal spans, rekey the copy, and grow right in one undo', () => {
  const link = schema.marks.link.create({ href: 'https://example.org/article', key: newKey(), depth: 0 })
  const strong = schema.marks.strong.create({ key: newKey(), depth: 1 })
  const source = editor(table('none', [cell('リンク', 1, 2, [link, strong]), cell('右')]))
  const before = source.view.state
  const slice = actions.copy(source.view, source.at(0, 1), 'row')!
  assert.deepEqual([slice.openStart, slice.openEnd], [0, 0])
  assert.equal(source.view.state, before)
  const copied = slice.content.firstChild!
  assert.equal(tableIndex(copied).caption, null)
  const original = table('first_row', [cell('A')], [cell('B')], [cell('C')])
  const e = editor(original)
  assert.ok(insertTableBand(e.view, e.at(1, 0), 'row', copied))
  assert.deepEqual(textRows(e.node), [['A', '', ''], ['リンク', '右'], ['B', '', ''], ['C', '', '']])
  const result = tableIndex(e.node)
  assert.deepEqual(e.node.attrs, original.attrs)
  assert.equal(result.caption, original.firstChild)
  assert.equal(result.rows[2].attrs.key, tableIndex(original).rows[1].attrs.key)
  assert.equal(result.grid.at(2, 0)!.cell, tableIndex(original).grid.at(1, 0)!.cell)
  assert.equal(result.grid.at(0, 2)!.cell.type, n.table_header)
  assert.equal(result.grid.at(0, 2)!.cell.attrs.scope, 'col')
  const pasted = result.grid.at(1, 1)!
  assert.equal(pasted.colspan, 2)
  const oldCell = tableIndex(copied).owners[0].cell
  assert.notEqual(pasted.cell.attrs.key, oldCell.attrs.key)
  assert.notEqual(result.rows[1].attrs.key, tableIndex(copied).rows[0].attrs.key)
  for (const mark of oldCell.firstChild!.marks) {
    const fresh = mark.type.isInSet(pasted.cell.firstChild!.marks)!
    assert.notEqual(fresh.attrs.key, mark.attrs.key)
    assert.deepEqual({ ...fresh.attrs, key: mark.attrs.key }, { ...mark.attrs })
  }
  assert.equal(undoDepth(e.view.state), 1)
  e.undo()
  assert.ok(e.node.eq(original))
})

test('column copy preserves vertical spans and inserting at B grows all destination columns down', () => {
  const src = editor(table('first_column', [cell('縦', 2), cell('x')], [cell('y')], [cell('下'), cell('z')]))
  const col = actions.copy(src.view, src.at(0, 0), 'column')!.content.firstChild!
  assert.deepEqual(textRows(col), [['縦'], [], ['下']])
  const original = table('first_column', [cell('A'), cell('B'), cell('C')])
  const e = editor(original)
  assert.ok(insertTableBand(e.view, e.at(0, 1), 'column', col))
  assert.deepEqual(textRows(e.node), [['A', '縦', 'B', 'C'], ['', '', ''], ['', '下', '', '']])
  const grid = tableIndex(e.node).grid
  assert.equal(grid.at(1, 1), grid.at(0, 1))
  assert.equal(grid.at(0, 1)!.cell.type, n.table_cell)
  assert.equal(grid.at(2, 0)!.cell.attrs.scope, 'row')
  e.undo()
  assert.ok(e.node.eq(original))
})

test('1×1 works along either axis, pads right or bottom, and resolves a saved target by cell key', () => {
  const band = table('first_row', [cell('X')])
  const e = editor(table('none', [cell('A'), cell('B')], [cell('C'), cell('D')]))
  const target = e.at(1, 1)
  assert.ok(insertTableBand(e.view, target, 'row', band))
  assert.deepEqual(textRows(e.node), [['A', 'B'], ['X', ''], ['C', 'D']])
  assert.ok(insertTableBand(e.view, target, 'column', band))
  assert.deepEqual(textRows(e.node), [['A', 'X', 'B'], ['X', '', ''], ['C', '', 'D']])
  assert.ok(actions.insert(e.view, target, 'column'))
  assert.deepEqual(textRows(e.node)[2], ['C', '', '', 'D'])
  const state = e.view.state
  for (const stale of [{ ...target, tablePos: 0 }, { ...target, tableAnchor: newKey() }, { ...target, cellKey: newKey() }]) {
    assert.equal(actions.copy(e.view, stale, 'row'), null)
    assert.equal(actions.remove(e.view, stale, 'row'), false)
    assert.equal(actions.insert(e.view, stale, 'column'), false)
  }
  assert.equal(e.view.state, state)
})

test('copy, cut and insert warn on the crossing owners without a document edit or undo event', () => {
  const original = table('none', [cell('跨ぐ', 2), cell('A')], [cell('B')])
  const e = editor(original)
  const at = e.at(1, 1)
  assert.equal(actions.copy(e.view, at, 'row'), null)
  assert.equal(actions.remove(e.view, at, 'row'), false)
  assert.equal(actions.insert(e.view, at, 'row'), false)
  assert.equal(tableFeedback(e.view.state)?.kind, 'warning')
  const marks = tableFeedbackPlugin.props.decorations!.call(tableFeedbackPlugin, e.view.state)!
  assert.ok(marks instanceof DecorationSet)
  const owner = tableIndex(original).owners[0]
  assert.deepEqual(marks.find().map(mark => mark.from), [e.pos + tableIndex(original).offsets.get(owner)!])
  assert.equal(e.node, original)
  assert.equal(undoDepth(e.view.state), 0)
  // Inserting before the top of the same merged owner leaves it intact.
  assert.ok(actions.insert(e.view, e.at(0, 0), 'row'))
  assert.equal(tableIndex(e.node).grid.at(2, 0)!.cell, owner.cell)
})

test('cut preflight detects header promotion before clipboard write, and copied spans respect destination headers', () => {
  const original = table('first_row', [cell('H')], [cell('本文', 2)], [])
  const e = editor(original)
  const header = e.at(0, 0)
  assert.ok(actions.copy(e.view, header, 'row'))
  assert.equal(actions.copy(e.view, header, 'row', true), null)
  assert.equal(actions.remove(e.view, header, 'row'), false)
  assert.match(tableFeedback(e.view.state)!.message, /ヘッダ/)
  const tall = table('none', [cell('高', 2)], [])
  assert.equal(insertTableBand(e.view, header, 'column', tall), false)
  assert.match(tableFeedback(e.view.state)!.message, /ヘッダ/)
  assert.equal(e.node, original)
  const wrongShape = table('none', [cell('A'), cell('B')], [cell('C'), cell('D')])
  assert.equal(insertTableBand(e.view, header, 'row', wrongShape), false)
  assert.equal(insertTableBand(e.view, header, 'column', wrongShape), false)
  assert.equal(e.node, original)
})

test('removing the last column or row leaves a keyed table that accepts a new band by NodeSelection', () => {
  for (const axis of ['row', 'column'] as const) {
    const original = table('first_row', [cell('last')])
    const e = editor(original)
    const at = e.at(0, 0)
    const band = actions.copy(e.view, at, axis, true)!.content.firstChild!
    assert.equal(e.node, original)
    assert.ok(actions.remove(e.view, at, axis))
    assert.ok(e.view.state.selection instanceof NodeSelection)
    const target = actions.target(e.view.state, e.view.state.selection.head)!
    assert.deepEqual(target, { tablePos: e.pos, tableAnchor: original.attrs.anchor, cellKey: null })
    assert.equal(actions.copy(e.view, at, axis), null)
    assert.ok(insertTableBand(e.view, target, axis, band))
    assert.deepEqual(textRows(e.node), [['last']])
    assert.equal(tableIndex(e.node).grid.at(0, 0)!.cell.type, n.table_header)
    e.undo(); e.undo()
    assert.ok(e.node.eq(original))
  }
})

test('padding and the incoming cells share one allocation limit', () => {
  const e = editor(table('none', [cell('A'), cell('B')], [cell('C'), cell('D')]))
  const wide = table('none', Array.from({ length: 33 }, () => cell('', 1, 1000)))
  const initial = e.node
  assert.equal(insertTableBand(e.view, e.at(0, 0), 'row', wide), false)
  assert.match(tableFeedback(e.view.state)!.message, /セル数/)
  assert.equal(e.node, initial)
  assert.equal(undoDepth(e.view.state), 0)
})

test('hover uses the top-left of a merged owner, leaves selection and undo intact, and clears on exit', () => {
  const original = table('none',
    [cell('northwest'), cell('north'), cell('northeast'), cell('right', 2)],
    [cell('west', 2), cell('hover', 2, 2)], [cell('other')])
  const e = editor(original)
  const index = tableIndex(original)
  const offset = e.pos + index.offsets.get(index.grid.at(1, 1)!)! + 1
  const td = { closest: () => td }
  const span = { closest: () => td }
  const view = Object.assign(e.view, { dom: { contains: (element: unknown) => element === td }, posAtDOM: () => offset })
  const events = tableHoverPlugin.props.handleDOMEvents!
  const selection = view.state.selection
  const enter = (target: unknown) => events.pointerover!.call(tableHoverPlugin, view, { target } as PointerEvent)
  enter(td)
  const hovered = view.state
  enter(span)
  assert.equal(view.state, hovered)
  assert.equal(view.state.selection, selection)
  assert.equal(view.state.doc.nodeAt(e.pos), original)
  assert.equal(undoDepth(view.state), 0)
  function marks() {
    const set = tableHoverPlugin.props.decorations!.call(tableHoverPlugin, view.state)
    return set instanceof DecorationSet ? set.find() : []
  }
  const decorations = marks()
  assert.equal(decorations.length, 4)
  for (const [row, col, name] of [
    [1, 1, 'table-cell-hover'], [0, 1, 'table-column-hover'],
    [0, 3, 'table-row-hover'], [1, 0, 'table-row-hover'],
  ] as const) {
    const slot = index.grid.at(row, col)!
    const pos = e.pos + index.offsets.get(slot)!
    assert.deepEqual(decorations.find(d => d.from === pos), Decoration.node(pos, pos + slot.cell.nodeSize, { class: name }))
  }
  events.pointerout!.call(tableHoverPlugin, view, { relatedTarget: null } as PointerEvent)
  assert.deepEqual(marks(), [])
})

test('pasting a block image into an inline cell rekeys the atom and preserves its settings', () => {
  const original = table('none', [cell('ABC')])
  const e = editor(original)
  const image = n.image.create({ key: newKey(), image_key: '01234567-89ab-7cde-8fab-0123456789ab',
    viewer_enabled: false, alt: 'moon', element_description: 'description', thumbnail: { height: '2em' } })
  const cellPos = e.pos + tableIndex(e.node).offsets.get(tableIndex(e.node).owners[0])! + 1
  const select = e.view.state.tr.setSelection(TextSelection.create(e.view.state.doc, cellPos + 1, cellPos + 2))
  e.view.dispatch(select)
  const paste = (slice: Slice) => {
    const copied = identityPlugin.props.transformPasted!.call(identityPlugin, slice, e.view, false)
    assert.equal(identityPlugin.props.handlePaste!.call(identityPlugin, e.view, {} as ClipboardEvent, copied), true)
  }
  paste(new Slice(Fragment.from(image), 0, 0))
  const edited = tableIndex(e.node).owners[0].cell
  assert.deepEqual(edited.children.map(node => node.type.name), ['text', 'inline_image', 'text'])
  assert.equal(edited.firstChild!.text, 'A')
  assert.equal(edited.lastChild!.text, 'C')
  const pasted = edited.child(1)
  assert.deepEqual({ ...pasted.attrs }, { ...image.attrs, key: pasted.attrs.key })
  assert.notEqual(pasted.attrs.key, image.attrs.key)
  assert.equal(pasted.marks.length, 0)
  e.undo()
  assert.ok(e.node.eq(original))
  // Unsupported block content leaves both the selection and its contents intact.
  const before = e.view.state
  paste(new Slice(Fragment.from(n.code_block.create(null, schema.text('code'))), 0, 0))
  assert.equal(e.view.state, before)
  // Open/closed paragraphs in a normal clipboard carry their line boundaries.
  const paragraphs = [n.paragraph.create(null, schema.text('first')), n.paragraph.create(),
    n.paragraph.create(null, schema.text('last'))]
  paste(new Slice(Fragment.fromArray(paragraphs), 1, 1))
  assert.equal(tableIndex(e.node).owners[0].cell.textContent, 'Afirst\n\nlastC')
  e.undo()
  assert.ok(e.node.eq(original))
})
