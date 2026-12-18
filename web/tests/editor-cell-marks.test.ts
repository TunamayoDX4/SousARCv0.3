import assert from 'node:assert/strict'
import { test } from 'node:test'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { NodeSelection, TextSelection, type Command, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { headingCommand, inlineCommand, linkCommand, linkSelectionState, markActive } from '../src/editor/commands.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { tableIndex } from '../src/editor/tableModel.ts'
import { cellPointSelection, extendCellRange, TableRangeSelection, tableSelectionPlugin } from '../src/editor/tableSelection.ts'
import type { BlockNode, EditableBody, InlineNode, TableCell, TextInlineNode } from '../src/reader/types.ts'

type Inline = InlineNode<true>
type TextInline = TextInlineNode<true>
type Table = Extract<BlockNode<true>, { type: 'table' }>
const external = 'https://example.com/doc'
const internal = 'sarcdoc:01a1cdde-1b0b-7a36-8d65-29143df2e2f1#AAAAAAAAAAA'
const text = (value: string): TextInline => ({ type: 'text', key: newKey(), text: value })
const wrap = (type: 'strong' | 'italic' | 'small', ...children: TextInline[]): TextInline => ({ type, key: newKey(), children })
const link = (href: string, ...children: TextInline[]) => ({ type: 'link' as const, key: newKey(), href, children })
const cell = (...children: Inline[]): TableCell<true> => ({ type: 'table_cell', key: newKey(), children })
const realCell = (table: Table, row: number, col: number) => {
  const node = table.body.rows[row].cols[col]
  assert.equal(node.type, 'table_cell')
  return node
}
function edit(overrides: Record<string, Inline[]>) {
  const table: Table = { type: 'table', header: { metadata: { key: newKey() }, settings: { header_position: 'first_column' } },
    body: { rows: ['1', '2', '3'].map(row => ({ type: 'table_row', key: newKey(), cols: [...'ABCD'].map(col => {
      const label = col + row
      return cell(...(overrides[label] ?? [text(label)]))
    }) })) } }
  const original: EditableBody = { schema_version: 9, 'doc-root': { type: 'section', anchor: newKey(),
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
    realCell(tableOf(expected), Number(label[1]) - 1, label.charCodeAt(0) - 65).children = children
  }
  assert.deepEqual(body, expected)
}

function checkRoundtrip(body: EditableBody) {
  const keys = new Set<string>()
  const visit = (node: { type?: string; key?: string; anchor?: string; children?: unknown[]; header?: Table['header']; body?: Table['body']; cols?: unknown[] }) => {
    if (node.type === 'dummy') return
    const key = node.key ?? node.anchor ?? node.header?.metadata.key
    assert.match(key ?? '', /^[\w-]{10}[AEIMQUYcgkosw048]$/)
    assert.ok(key && !keys.has(key), `unique key ${key}`)
    keys.add(key)
    const children = node.children ?? node.body?.rows ?? node.cols ?? []
    children.forEach(child => visit(child as Parameters<typeof visit>[0]))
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
    assert.deepEqual(realCell(table, 1, 3), realCell(originalTable, 1, 3))
    assert.deepEqual(realCell(table, 2, 0), realCell(originalTable, 2, 0))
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
    const c3Link = realCell(tableOf(applied), 2, 2).children[0]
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
  assert.deepEqual(realCell(tableOf(e.body), 2, 1), realCell(tableOf(e.original), 2, 1))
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
  const [prefix, target] = realCell(tableOf(e.body), 1, 1).children
  assert.deepEqual(prefix, { ...realCell(tableOf(e.original), 1, 1).children[0], text: 'B' })
  assert.equal(target.type, 'link')
  assert.equal(target.href, internal)
  assert.equal(linkSelectionState(e.state).href, internal)
  e.dispatch(e.state.tr.setSelection(TextSelection.create(e.state.doc, e.at(2, 1))))
  e.run(linkCommand(external))
  const inserted = realCell(tableOf(e.body), 2, 1).children[0]
  assert.equal(inserted.type, 'link')
  assert.equal(inserted.href, external)
  assert.equal(inserted.children[0].type, 'text')
  assert.equal(inserted.children[0].text, external)
  checkRoundtrip(e.body)
})

const image = (): Inline => ({ type: 'inline_image', key: newKey(),
  image_key: '01234567-89ab-7cde-8fab-0123456789ab', viewer_enabled: true, alt: '画像', element_description: '説明' })

test('rectangle formatting skips inline images and empty cells while applying to text on both sides', () => {
  const first = wrap('italic', text('最初'))
  const second = text('次')
  const between = image(), only = image()
  const e = edit({ B2: [first, between, second], C2: [only], B3: [], C3: [text('終端')] })
  const selection = e.range(true)
  assert.equal(markActive(e.state, 'italic'), true)
  assert.equal(headingCommand(2)(e.state), false)
  e.run(inlineCommand('strong'))
  e.run(linkCommand(external))
  const after = tableOf(e.body)
  const nodes = realCell(after, 1, 1).children
  for (const i of [0, 2]) {
    const outer = nodes[i]
    assert.equal(outer.type, 'link')
    assert.equal(outer.href, external)
    const inner = outer.children[0]
    if (i === 0) {
      assert.equal(inner.type, 'italic')
      assert.equal(inner.key, first.key)
      assert.equal(inner.children[0].type, 'strong')
    } else assert.equal(inner.type, 'strong')
  }
  assert.deepEqual(nodes[1], between)
  assert.deepEqual(realCell(after, 1, 2).children, [only])
  assert.deepEqual(realCell(after, 2, 1).children, [])
  assert.deepEqual(e.state.selection.toJSON(), selection)
  checkRoundtrip(e.body)
  e.run(linkCommand(null))
  e.run(inlineCommand('strong'))
  assert.deepEqual(e.body, e.original)
})

test('image-only owners support selection and keyboard range extension without enabling inline formatting', () => {
  const e = edit({ B2: [image()], C2: [image()], B3: [], C3: [image()] })
  // The interior of an image-only cell resolves immediately before or after the image.
  const table = e.state.doc.firstChild!.child(2)
  const index = tableIndex(table)
  const tablePos = 1 + e.state.doc.firstChild!.child(0).nodeSize + e.state.doc.firstChild!.child(1).nodeSize
  const pos = tablePos + index.offsets.get(index.grid.at(1, 1)!)!
  for (const offset of [1, 2]) {
    const sel = cellPointSelection(e.state.doc.resolve(pos + offset))
    assert.ok(sel instanceof NodeSelection)
    assert.equal(sel.from, pos + 1)
    e.dispatch(e.state.tr.setSelection(sel))
    const decorations = tableSelectionPlugin.props.decorations!.call(tableSelectionPlugin, e.state)
    assert.ok(decorations)
    assert.equal(inlineCommand('strong')(e.state), false)
    assert.equal(linkCommand(external)(e.state), false)
    e.run(extendCellRange(0, 1))
    assert.ok(e.state.selection instanceof TableRangeSelection)
    assert.equal(e.state.selection.$head.nodeAfter?.type, schema.nodes.inline_image)
    assert.equal(inlineCommand('strong')(e.state), false)
    assert.equal(linkCommand(external)(e.state), false)
    assert.equal(e.state.selection.content().content.firstChild?.type, schema.nodes.table)
    e.run(extendCellRange(0, -1))
    assert.ok(e.state.selection instanceof NodeSelection)
    assert.equal(e.state.selection.from, pos + 1)
  }
})

test('a pointer gesture can begin in an image-only cell and extend into a paragraph cell', () => {
  const e = edit({ B2: [image()] })
  const imagePos = e.at(1, 1)
  const textPos = e.at(1, 2)
  const win = new EventTarget()
  const reader = { clientLeft: 0, clientWidth: 200, scrollLeft: 0, getBoundingClientRect: () => ({ left: 0 }) }
  const row = { getBoundingClientRect: () => ({ left: 0, right: 200, top: 0, bottom: 40 }) }
  const cells = [0, 1].map(col => ({ col, closest: (name: string) => name === 'table' ? { rows: [row] } : reader }))
  const root = Object.assign(new EventTarget(), {
    defaultView: win, documentElement: { clientWidth: 800, clientHeight: 600 },
    elementFromPoint: (x: number) => ({ closest: () => cells[Math.floor(x / 100)] }),
  })
  const dom = Object.assign(new EventTarget(), {
    ownerDocument: root, contains: () => true, closest: () => null,
    clientTop: 0, clientHeight: 100, scrollTop: 0, getBoundingClientRect: () => ({ top: 0 }),
  })
  const view = { dom, root, editable: true, focus() {}, get state() { return e.state }, dispatch: e.dispatch,
    posAtDOM: ({ col }: { col: number }) => col === 0 ? imagePos : textPos,
    posAtCoords: ({ left }: { left: number }) => ({ pos: left < 100 ? imagePos : textPos }),
  } as unknown as EditorView
  const plugin = e.state.plugins.find(plugin => plugin.props.handleDOMEvents?.pointerdown)!
  function pointer(type: string, x: number) {
    const event = Object.assign(new Event(type, { cancelable: true }), {
      pointerId: 1, pointerType: 'mouse', isPrimary: true, button: 0, buttons: type === 'pointerup' ? 0 : 1,
      clientX: x, clientY: 10,
    }) as PointerEvent
    root.dispatchEvent(event)
    if (type === 'pointerdown') plugin.props.handleDOMEvents!.pointerdown!.call(plugin, view, event)
  }
  pointer('pointerdown', 25)
  assert.ok(e.state.selection instanceof NodeSelection)
  assert.equal(e.state.selection.from, imagePos)
  pointer('pointerup', 125)
  const selection = e.state.selection
  assert.ok(selection instanceof TableRangeSelection)
  assert.equal(selection.anchor, imagePos)
  assert.equal(selection.head, textPos)
  assert.equal(selection.area.rect.cells.length, 2)
  assert.deepEqual(e.body, e.original)
})

for (const target of ['cell', 'paragraph'] as const) {
  test(`${target} selection formats text across an image without putting any marks on the image`, () => {
    const picture = image(), first = text('月'), last = text('影')
    const e = edit({ B2: [first, picture, last] })
    if (target === 'paragraph') {
      const paragraph = schema.nodes.paragraph.create({ key: newKey() }, e.state.doc.resolve(e.at(1, 1)).parent.content)
      // Move the inline content to a paragraph, preserving all identities.
      e.dispatch(e.state.tr.delete(e.at(1, 1), e.at(1, 1) + 3))
      e.dispatch(e.state.tr.insert(1 + e.state.doc.firstChild!.content.size, paragraph))
    }
    let pos = -1
    e.state.doc.descendants((node, at) => { if (node.attrs.key === picture.key) pos = at })
    assert.ok(pos >= 0)
    const before = e.body
    for (const [from, to] of [[pos, pos + 1], [pos - 1, pos + 2]]) {
      e.dispatch(e.state.tr.setSelection(TextSelection.create(e.state.doc, from, to)))
      const onlyImage = from === pos
      assert.equal(inlineCommand('strong')(e.state), !onlyImage)
      assert.equal(linkCommand(external)(e.state), !onlyImage)
      assert.equal(linkSelectionState(e.state).canApply, !onlyImage)
      assert.equal(headingCommand(2)(e.state, e.dispatch), false)
      assert.deepEqual(e.body, before)
    }
    e.run(inlineCommand('strong'))
    e.run(linkCommand(external))
    const doc = e.state.doc
    assert.deepEqual(doc.nodeAt(pos)?.marks, [])
    for (const at of [pos - 1, pos + 1]) {
      const marks = doc.nodeAt(at)!.marks
      assert.ok(schema.marks.strong.isInSet(marks))
      assert.equal(schema.marks.link.isInSet(marks)?.attrs.href, external)
    }
    assert.notEqual(schema.marks.link.isInSet(doc.nodeAt(pos - 1)!.marks)?.attrs.key,
      schema.marks.link.isInSet(doc.nodeAt(pos + 1)!.marks)?.attrs.key)
    assert.deepEqual(linkSelectionState(e.state), { href: external, mixed: false, canApply: true, canRemove: true })
    checkRoundtrip(e.body)
    e.run(linkCommand(null))
    e.run(inlineCommand('strong'))
    assert.deepEqual(e.body, before)
  })
}

test('an actual image click in a mixed cell selects the atom without changing a dragged range', () => {
  const e = edit({ B2: [text('月'), image(), text('影')] })
  const start = e.at(1, 1), pos = start + 1
  const element = { closest: () => element }
  const view = { editable: true, dom: { contains: () => true }, posAtDOM: () => pos,
    get state() { return e.state }, dispatch: e.dispatch } as unknown as EditorView
  function click() {
    const event = Object.assign(new Event('click', { cancelable: true }), { button: 0 })
    Object.defineProperty(event, 'target', { value: element })
    return tableSelectionPlugin.props.handleDOMEvents!.click!.call(tableSelectionPlugin, view, event as PointerEvent)
  }
  e.dispatch(e.state.tr.setSelection(cellPointSelection(e.state.doc.resolve(pos))))
  assert.ok(e.state.selection instanceof TextSelection && e.state.selection.empty)
  assert.equal(click(), true)
  assert.ok(e.state.selection instanceof NodeSelection)
  assert.equal(e.state.selection.from, pos)
  const dragged = TextSelection.create(e.state.doc, start, start + 3)
  e.dispatch(e.state.tr.setSelection(dragged))
  assert.equal(click(), false)
  assert.ok(e.state.selection.eq(dragged))
  assert.deepEqual(e.body, e.original)
})
