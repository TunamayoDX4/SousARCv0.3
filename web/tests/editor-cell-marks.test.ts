import assert from 'node:assert/strict'
import { test } from 'node:test'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { TextSelection, type Command, type Transaction } from 'prosemirror-state'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { inlineCommand, linkCommand, linkSelectionState, markActive } from '../src/editor/commands.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { tableIndex } from '../src/editor/tableModel.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'
import type { BlockNode, EditableBody, InlineNode, TableCell } from '../src/reader/types.ts'

type Inline = InlineNode<true>
type Table = Extract<BlockNode<true>, { type: 'table' }>
const external = 'https://example.com/doc'
const internal = 'sarcdoc:01a1cdde-1b0b-7a36-8d65-29143df2e2f1#AAAAAAAAAAA'
const text = (value: string): Inline => ({ type: 'text', key: newKey(), text: value })
const wrap = (type: 'strong' | 'italic' | 'small', ...children: Inline[]): Inline => ({ type, key: newKey(), children })
const link = (href: string, ...children: Inline[]) => ({ type: 'link' as const, key: newKey(), href, children })
const cell = (...children: Inline[]): TableCell<true> => ({ type: 'table_cell', key: newKey(), children })

function edit(overrides: Record<string, Inline[]>) {
  const table: Table = { type: 'table', anchor: newKey(), header_position: 'first_column',
    children: ['1', '2', '3'].map(row => ({ type: 'table_row', key: newKey(), children: [...'ABCD'].map(col => {
      const label = col + row
      return cell(...(overrides[label] ?? [text(label)]))
    }) })) }
  const original: EditableBody = { schema_version: 4, 'doc-root': { type: 'section', anchor: newKey(),
    heading: { level: 1, title: '本文' }, children: [
      { type: 'paragraph', key: newKey(), children: [text('前'), link(external, text('本文の前のリンク'))] },
      table,
      { type: 'paragraph', key: newKey(), children: [wrap('strong', text('後'))] },
    ] } }
  let state = createEditorState(original)
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  function at(row: number, col: number) {
    const root = state.doc.firstChild!
    const pos = 1 + root.child(0).nodeSize + root.child(1).nodeSize
    const index = tableIndex(root.child(2))
    return pos + index.offsets.get(index.grid.at(row, col)!)! + 1
  }
  return {
    original, dispatch, at,
    get state() { return state },
    get body() { return docToBody(state.doc) },
    run(command: Command) { assert.ok(command(state, dispatch)) },
    range(reversed: boolean) {
      const b2 = state.doc.resolve(at(1, 1)), c3 = state.doc.resolve(at(2, 2))
      const selection = reversed ? TableRangeSelection.between(c3, b2) : TableRangeSelection.between(b2, c3)
      assert.ok(selection)
      dispatch(state.tr.setSelection(selection))
      return selection.toJSON()
    },
  }
}

function tableOf(body: EditableBody) {
  const table = body['doc-root'].children[1]
  assert.equal(table.type, 'table')
  return table
}

function checkCells(body: EditableBody, before: EditableBody, changes: Record<string, Inline[]>) {
  const expected = structuredClone(before)
  for (const [label, children] of Object.entries(changes)) {
    tableOf(expected).children[Number(label[1]) - 1].children[label.charCodeAt(0) - 65].children = children
  }
  assert.deepEqual(body, expected)
}

function checkRoundtrip(body: EditableBody) {
  const keys = new Set<string>()
  const visit = (node: { key?: string; anchor?: string; children?: unknown[] }) => {
    const key = node.key ?? node.anchor
    assert.match(key ?? '', /^[\w-]{10}[AEIMQUYcgkosw048]$/)
    assert.ok(key && !keys.has(key), `unique key ${key}`)
    keys.add(key)
    node.children?.forEach(child => visit(child as Parameters<typeof visit>[0]))
  }
  visit(body['doc-root'])
  assert.deepEqual(docToBody(bodyToDoc(body)), body)
}

for (const reversed of [false, true]) {
  const direction = reversed ? 'reverse' : 'forward'

  test(`mark state and toggle use the full rectangle ranges in ${direction} order`, () => {
    const e = edit({ D2: [wrap('strong', text('D2'))], A3: [wrap('strong', text('A3'))],
      C3: [text('最初'), wrap('italic', text('最後'))] })
    const selection = e.range(reversed)
    assert.equal(markActive(e.state, 'strong'), false)
    assert.equal(markActive(e.state, 'italic'), true)
    e.run(inlineCommand('strong'))
    assert.equal(markActive(e.state, 'strong'), true)
    const table = tableOf(e.body)
    const originalTable = tableOf(e.original)
    for (const row of [1, 2]) {
      for (const col of [1, 2]) {
        const $from = e.state.doc.resolve(e.at(row, col))
        assert.ok($from.parent.children.every(node => schema.marks.strong.isInSet(node.marks)))
      }
    }
    assert.deepEqual(table.children[1].children[3], originalTable.children[1].children[3])
    assert.deepEqual(table.children[2].children[0], originalTable.children[2].children[0])
    assert.deepEqual(e.state.selection.toJSON(), selection)
    e.run(undo)
    assert.deepEqual(e.body, e.original)
    e.run(inlineCommand('italic'))
    assert.equal(markActive(e.state, 'italic'), false)
  })

  test(`cell links apply, retarget and remove in ${direction} order while preserving formatting and history`, () => {
    const b2 = link(external, wrap('italic', text('折り返しのある長い文章'.repeat(12) + '\n二行目')), text('末尾'))
    const label = text('既存のリンク')
    const oldLink = link(internal, link(external, label))
    const c2 = wrap('strong', text('先頭'), oldLink, wrap('small', text('末尾')))
    const c3 = text('C3\n終端')
    const empty = [link(external, text('')), wrap('italic')]
    const e = edit({ B2: [b2], C2: [c2], D2: [link(internal, text('外側 D2'))],
      A3: [link(internal, text('外側 A3'))], B3: empty, C3: [c3] })
    const selection = e.range(reversed)
    const mixed = { href: null, mixed: true, canApply: true, canRemove: true }
    assert.deepEqual(linkSelectionState(e.state), mixed)

    e.run(linkCommand(external))
    assert.equal(undoDepth(e.state), 1)
    assert.deepEqual(e.state.selection.toJSON(), selection)
    assert.deepEqual(linkSelectionState(e.state), { ...mixed, href: external, mixed: false })
    const applied = e.body
    const c3Link = tableOf(applied).children[2].children[2].children[0]
    assert.equal(c3Link.type, 'link')
    assert.equal(c2.type, 'strong')
    const c2WithoutLinks = { ...c2, children: [c2.children[0], label, c2.children[2]] }
    const c2Link = { ...oldLink, href: external, children: [c2WithoutLinks] }
    checkCells(applied, e.original, { C2: [c2Link], C3: [{ ...c3Link, href: external, children: [c3] }] })
    checkRoundtrip(applied)

    const unchanged = e.state
    e.run(linkCommand(external))
    assert.equal(e.state, unchanged)
    e.run(linkCommand(internal))
    const retargeted = e.body
    checkCells(retargeted, applied, { B2: [{ ...b2, href: internal }], C2: [{ ...c2Link, href: internal }],
      C3: [{ ...c3Link, href: internal }] })
    assert.deepEqual(linkSelectionState(e.state), { ...mixed, href: internal, mixed: false })
    assert.deepEqual(e.state.selection.toJSON(), selection)
    assert.equal(undoDepth(e.state), 2)

    e.run(linkCommand(null))
    const removed = e.body
    checkCells(removed, e.original, { B2: b2.children, C2: [c2WithoutLinks], C3: [c3] })
    checkRoundtrip(removed)
    assert.deepEqual(linkSelectionState(e.state), { href: null, mixed: false, canApply: true, canRemove: false })
    assert.deepEqual(e.state.selection.toJSON(), selection)
    assert.equal(linkCommand(null)(e.state), false)
    assert.equal(undoDepth(e.state), 3)
    for (const body of [retargeted, applied, e.original]) {
      e.run(undo)
      assert.deepEqual(e.body, body)
      assert.deepEqual(e.state.selection.toJSON(), selection)
    }
    for (const body of [applied, retargeted, removed]) {
      e.run(redo)
      assert.deepEqual(e.body, body)
    }
  })
}

test('rectangle link state ignores empty cells and exposes removal for different targets', () => {
  const e = edit({ B2: [link(external, text('B2'))], C2: [], B3: [wrap('small', text(''))],
    C3: [link(external, text('C3'))] })
  e.range(false)
  assert.deepEqual(linkSelectionState(e.state), { href: external, mixed: false, canApply: true, canRemove: true })
  e.dispatch(e.state.tr.setSelection(TextSelection.create(e.state.doc, e.at(2, 2) + 1)))
  e.run(linkCommand(internal))
  e.range(false)
  assert.deepEqual(linkSelectionState(e.state), { href: null, mixed: true, canApply: true, canRemove: true })
  e.run(linkCommand(null))
  assert.deepEqual(tableOf(e.body).children[2].children[1], tableOf(e.original).children[2].children[1])
  assert.equal(markActive(e.state, 'link'), false)
})

test('link commands are unavailable when the rectangle has no text', () => {
  const e = edit({ B2: [], C2: [text('')], B3: [wrap('strong')], C3: [link(internal, text(''))] })
  e.range(true)
  assert.deepEqual(linkSelectionState(e.state), { href: null, mixed: false, canApply: false, canRemove: false })
  for (const href of [external, internal, null]) {
    assert.equal(linkCommand(href)(e.state), false)
    assert.equal(linkCommand(href)(e.state, e.dispatch), false)
  }
  assert.deepEqual(e.body, e.original)
  assert.equal(undoDepth(e.state), 0)
})

test('ordinary text selection and link insertion in an empty cell still use text selection behavior', () => {
  const e = edit({ B3: [] })
  const b2 = e.at(1, 1)
  e.dispatch(e.state.tr.setSelection(TextSelection.create(e.state.doc, b2 + 1, b2 + 2)))
  e.run(linkCommand(internal))
  const [prefix, target] = tableOf(e.body).children[1].children[1].children
  assert.deepEqual(prefix, { ...tableOf(e.original).children[1].children[1].children[0], text: 'B' })
  assert.equal(target.type, 'link')
  assert.equal(target.href, internal)
  assert.equal(linkSelectionState(e.state).href, internal)
  e.dispatch(e.state.tr.setSelection(TextSelection.create(e.state.doc, e.at(2, 1))))
  e.run(linkCommand(external))
  const inserted = tableOf(e.body).children[2].children[1].children[0]
  assert.equal(inserted.type, 'link')
  assert.equal(inserted.href, external)
  assert.equal(inserted.children[0].type, 'text')
  assert.equal(inserted.children[0].text, external)
  checkRoundtrip(e.body)
})
