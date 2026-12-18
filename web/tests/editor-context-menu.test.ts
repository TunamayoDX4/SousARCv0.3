import assert from 'node:assert/strict'
import { mock, test, type TestContext } from 'node:test'
import { Fragment, Slice } from 'prosemirror-model'
import { EditorState, TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { EditorClipboard, editorClipboardGuard } from '../src/editor/editorClipboard.ts'
import { editorMenuItems, validateEditorMenu } from '../src/editor/editorMenuConfig.ts'
import { editorTarget, registerEditorMenu } from '../src/editor/editorMenuTarget.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'
import { schema } from '../src/editor/schema.ts'
import { tableAxisActions } from '../src/editor/tableAxis.ts'
import type { TableAxisActions } from '../src/editor/tableAxisActions.ts'
import { tableFeedback, tableFeedbackPlugin } from '../src/editor/tableFeedback.ts'
import { isCell, makeTable, selectedTable } from '../src/editor/tableModel.ts'
import type { MenuItem } from '../src/reader/contextMenuTypes.ts'
import { menuSnapshot, resolveMenu } from '../src/reader/menuStack.ts'

const html = '<p data-pm-slice="1 1 []"><strong><a href="https://example.org">本文</a></strong></p>'
const target = { tablePos: 2, tableAnchor: 'table', cellKey: 'outside-selection' }
const axis = { target, axis: 'column' } as const
const v9TableLabels = ['セル内で段落を分割', '表の詳細設定']

function fixture() {
  const n = schema.nodes
  const doc = n.doc.create(null, n.root_section.create(null, [n.root_heading.create(), n.paragraph.create(null, schema.text('本文'))]))
  const selected = TextSelection.create(doc, 4, 6)
  let state = EditorState.create({ doc, selection: selected })
  const pasteText = mock.fn()
  const pasteHTML = mock.fn()
  const view = {
    get state() { return state },
    dispatch(tr: Transaction) { state = state.apply(tr) },
    serializeForClipboard: () => ({ dom: { innerHTML: html }, text: '本文' }),
    pasteText, pasteHTML,
  } as unknown as EditorView
  const actions = {
    target: () => target, copy: mock.fn<TableAxisActions['copy']>(() => selected.content()),
    remove: mock.fn(() => true), insert: mock.fn(() => true),
  }
  const notice = mock.fn<(message: string) => void>()
  const clipboard = new EditorClipboard(view, actions, notice)
  return { view, actions, notice, clipboard, pasteText, pasteHTML, selected }
}

function native(type: string, initial: Record<string, string> = {}) {
  const data = new Map(Object.entries(initial))
  return { data, event: { type, clipboardData: {
    setData(key: string, value: string) { data.set(key, value) },
    getData: (key: string) => data.get(key) ?? '',
    get types() { return [...data.keys()] },
  }, preventDefault: mock.fn(), stopImmediatePropagation: mock.fn() } as unknown as ClipboardEvent }
}

function tableMenu(t: TestContext, anchor: string, head = anchor) {
  const n = schema.nodes
  const cell = (key: string, rowspan = 1, colspan = 1) =>
    n.table_cell.create({ key, rowspan, colspan }, n.paragraph.create(null, schema.text(key)))
  const table = makeTable('table', 'first_row', null, [
    n.table_row.create(null, [cell('H', 1, 2), cell('I')]),
    n.table_row.create(null, [cell('A'), cell('B', 2), cell('C')]),
    n.table_row.create(null, [cell('D'), cell('E')]),
  ])
  const heading = n.root_heading.create()
  const doc = n.doc.create(null, n.root_section.create(null, [heading, table]))
  const cells = new Map<string, number>()
  doc.descendants((node, pos) => { if (isCell(node)) cells.set(node.attrs.key, pos + 2) })
  const from = cells.get(anchor)!, to = cells.get(head)!
  const selection = anchor === head ? TextSelection.create(doc, from) : TableRangeSelection.between(doc.resolve(from), doc.resolve(to))
  assert.ok(selection)
  let state = EditorState.create({ doc, selection, plugins: [tableFeedbackPlugin] })

  // Give the real menu layers a table ancestor and use document positions as hit coordinates.
  const dom = { pos: 1 + heading.nodeSize, childNodes: [] as unknown[] }
  const wrapper = { parentElement: dom, parentNode: dom, matches: (s: string) => s.includes('.reader-table') }
  dom.childNodes.push(wrapper)
  function hit(key: string, keyboard = false) {
    const pos = cells.get(key)!
    const element = {
      pos: pos - 1, parentElement: wrapper, matches: () => false,
      closest(s: string) { return wrapper.matches(s) ? wrapper : s === 'td, th' ? this : null },
    } as unknown as Element
    return { element, x: pos, y: 0, keyboard }
  }
  const view = {
    dom, get state() { return state }, focus: mock.fn(),
    dispatch(tr: Transaction) { state = state.apply(tr) },
    posAtDOM: (node: { pos: number }) => node.pos,
    posAtCoords: ({ left }: { left: number }) => ({ pos: left }),
  } as unknown as EditorView
  const actions = { ...tableAxisActions, insert: mock.fn<TableAxisActions['insert']>(() => true) }
  const notice = mock.fn<(message: string) => void>()
  const clipboard = new EditorClipboard(view, actions, notice)
  t.after(registerEditorMenu(view, actions, clipboard, () => assert.fail('unexpected deletion')))
  return { view, actions, notice, clipboard, hit }
}

function action(items: MenuItem[], id: string) {
  const item = items.find(item => item.kind === 'action' && item.id === id)
  assert.ok(item?.kind === 'action' && !item.disabled, id)
  return item
}

test('editor configuration validates the command, section/item identity and conditions', () => {
  const section = { id: 'fmt', items: [{ id: 'weight', command: 'bold' }] }
  assert.deepEqual(validateEditorMenu([section])[0].items[0].command, 'bold')
  for (const invalid of [[section, section], [{ ...section, id: 'weight' }], [{ ...section, when: 'tab' }],
    [{ ...section, items: [{ id: 'i', command: 'typo' }] }],
    [{ ...section, items: [{ id: 'i', command: 'cut', enabledWhen: 'typo' }] }],
    [{ ...section, when: 'cell', items: [{ id: 'i', command: 'cell-merge', visibleWhen: 'selection' }] }]]) {
    assert.throws(() => validateEditorMenu(invalid))
  }
  const bind = () => ({ run() {} })
  const body = editorMenuItems('body', false, bind)
  assert.ok(body.every(item => item.kind !== 'submenu'))
  assert.equal(body[0].kind === 'action' && body[0].disabled, true)
  const table = [...editorMenuItems('body', true, bind), ...editorMenuItems('cell', true, bind)]
  assert.deepEqual(table.filter(item => item.kind === 'submenu').map(item => item.label), ['行の操作', '列の操作'])
  assert.deepEqual(table.filter(item => item.kind === 'action').map(item => item.label).filter(label => !v9TableLabels.includes(label)),
    ['コピー', '切り取り', '貼り付け', '書式なし貼り付け', '太字', '斜体', '傍点', '小字', '打ち消し線', 'ルビ', '文字色', '背景色'])
  for (const [axis, name] of [['row', '行'], ['column', '列']]) {
    const group = table.find(item => item.kind === 'submenu' && item.id === axis)
    assert.ok(group?.kind === 'submenu')
    assert.deepEqual(group.items.map(item => item.kind === 'action' && [item.id, item.label]), [
      [`${axis}-insert`, `空の${name}を挿入`], [`${axis}-add`, `空の${name}を追加`],
      [`${axis}-copy`, `${name}をコピー`], [`${axis}-cut`, `${name}を切り取り`],
      [`${axis}-paste`, `クリップボードの${name}を挿入`], [`${axis}-paste-after`, `クリップボードの${name}を追加`],
    ])
  }
})

test('the cell layer uses the prospective selection for inspection, right-click and keyboard menus', t => {
  const { view, hit, actions } = tableMenu(t, 'D', 'A')
  const before = view.state
  for (const [key, label] of [['D', 'セル結合'], ['B', '結合の解除'], ['H', '結合の解除'], ['C', '']]) {
    const items = resolveMenu(hit(key))
    if (key === 'C') {
      const splitParagraph = items.find(item => item.kind === 'action' && item.label === 'セル内で段落を分割')
      assert.ok(splitParagraph?.kind === 'action' && !splitParagraph.disabled)
    }
    // v9 adds cell paragraph and table settings actions. Retain the order and grouping of existing actions.
    const labels = items.map(item => item.kind === 'separator' ? '|' : item.label)
      .filter(label => !v9TableLabels.includes(label))
      .filter((label, i, all) => label !== '|' || all[i - 1] !== '|')
    assert.deepEqual(labels.slice(labels.indexOf('打ち消し線')),
      ['打ち消し線', 'ルビ', '文字色', '背景色', '|', ...(label ? [label] : []), '行の操作', '列の操作', '|', '削除'])
    assert.equal(action(items, 'delete-block').danger, true)
    assert.equal(view.state, before)
  }
  const range = resolveMenu(hit('D'))
  assert.deepEqual(menuSnapshot(range), menuSnapshot(resolveMenu(hit('A', true))))
  action(range, 'cell-merge').run()
  assert.equal(tableFeedback(view.state)?.kind, 'confirm')
  assert.equal(view.state.doc, before.doc)

  const click = hit('B')
  const target = editorTarget(view, click, actions)!
  const invocation = { ...click, target }
  const items = resolveMenu(invocation)
  assert.deepEqual(menuSnapshot(items), menuSnapshot(resolveMenu(click)))
  view.dispatch(view.state.tr.setSelection(target.state.selection))
  assert.deepEqual(menuSnapshot(items), menuSnapshot(resolveMenu(hit('B', true))))
  action(items, 'cell-split').run()
  assert.equal(selectedTable(view.state)?.slot?.rowspan, 1)
  assert.equal(view.state.selection.$head.parent.textContent, 'B')
})

test('a range spanning header and body cells keeps the merge action and its warning', t => {
  const { view, hit } = tableMenu(t, 'H', 'B')
  const { doc } = view.state
  action(resolveMenu(hit('B', true)), 'cell-merge').run()
  assert.match(tableFeedback(view.state)!.message, /ヘッダセル/)
  assert.equal(view.state.doc, doc)
})

test('selected text in a single merged cell offers split and a stale menu cannot split another cell', t => {
  const { view, hit } = tableMenu(t, 'H')
  const { doc, selection } = view.state
  view.dispatch(view.state.tr.setSelection(TextSelection.create(doc, selection.head, selection.head + 1)))
  const items = resolveMenu(hit('H', true))
  const split = action(items, 'cell-split')
  assert.equal(items.some(item => item.kind === 'action' && item.id === 'cell-merge'), false)
  view.dispatch(view.state.tr.setSelection(TextSelection.create(doc, hit('B').x)))
  split.run()
  assert.equal(view.state.doc, doc)
})

test('blank and retried clipboard additions preserve the clicked cell and leave insertions before it', async t => {
  const { view, actions, clipboard, notice, hit } = tableMenu(t, 'A', 'D')
  const click = hit('A')
  const items = resolveMenu(click)
  const clicked = actions.target(view.state, click.x)!
  const run = t.mock.method(clipboard, 'run')
  for (const axis of ['row', 'column']) {
    const group = items.find(item => item.kind === 'submenu' && item.id === axis)
    assert.ok(group?.kind === 'submenu')
    for (const after of [true, false]) {
      const expected = after ? { ...clicked, placement: 'after' } : clicked
      action(group.items, `${axis}-${after ? 'add' : 'insert'}`).run()
      assert.deepEqual(actions.insert.mock.calls.at(-1)!.arguments, [view, expected, axis])
      action(group.items, `${axis}-${after ? 'paste-after' : 'paste'}`).run()
      await run.mock.calls.at(-1)!.result
      assert.match(notice.mock.calls.at(-1)!.arguments[0], /Ctrl\+V/)
      clipboard.handleNative(native('paste', { 'text/html': html }).event)
      assert.deepEqual(actions.insert.mock.calls.at(-1)!.arguments, [view, expected, axis, html])
    }
  }
  assert.equal(actions.insert.mock.callCount(), 8)
})

test('denied axis cut remembers the clicked cell and validates before writing both native formats', async () => {
  const { view, actions, notice, clipboard } = fixture()
  await clipboard.run('cut', axis) // Node has no browser clipboard.
  assert.match(notice.mock.calls.at(-1)!.arguments[0], /Ctrl\+X/)
  assert.equal(actions.remove.mock.callCount(), 0)
  const { event, data } = native('cut')
  clipboard.handleNative(event)
  assert.deepEqual(actions.copy.mock.calls[0].arguments, [view, target, 'column', true])
  assert.deepEqual([...data.entries()], [['text/html', html], ['text/plain', '本文']])
  assert.deepEqual(actions.remove.mock.calls[0].arguments, [view, target, 'column'])
  assert.equal(view.state.doc.textContent, '本文')
})

test('native fallback failure preserves both the source and the action for a retry', async () => {
  const { actions, clipboard } = fixture()
  await clipboard.run('cut', axis)
  const { event } = native('cut')
  event.clipboardData!.setData = () => { throw new Error('clipboard blocked') }
  clipboard.handleNative(event)
  assert.equal(actions.remove.mock.callCount(), 0)
  clipboard.handleNative(native('cut').event)
  assert.equal(actions.remove.mock.callCount(), 1)
})

test('native fallback preserves raw HTML, plain-only intent and an invalid empty axis payload', async () => {
  const { clipboard, view, pasteText, pasteHTML, actions } = fixture()
  const data = { 'text/html': html, 'text/plain': '本文' }
  for (const operation of ['paste', 'paste-plain'] as const) {
    await clipboard.run(operation)
    clipboard.handleNative(native('paste', data).event)
  }
  assert.equal(pasteText.mock.calls[0].arguments[0], '本文')
  assert.equal(pasteHTML.mock.calls[0].arguments[0], html)
  await clipboard.run('paste', axis)
  clipboard.handleNative(native('paste', { 'text/plain': 'not a column' }).event)
  assert.deepEqual(actions.insert.mock.calls[0].arguments, [view, target, 'column', ''])
  await clipboard.run('paste', axis)
  clipboard.cancel()
  clipboard.handleNative(native('paste', data).event)
  assert.equal(actions.insert.mock.callCount(), 1)
})

test('clipboard guard consumes a rejected or empty parsed fragment before it can delete selected text', () => {
  const { view } = fixture()
  const guard = editorClipboardGuard.props.handlePaste!.bind(editorClipboardGuard)
  assert.equal(guard(view, native('paste').event, Slice.empty), true)
  const para = schema.nodes.paragraph.create()
  assert.equal(guard(view, native('paste').event, new Slice(Fragment.from(para), 1, 1)), true)
  assert.equal(guard(view, native('paste').event, view.state.selection.content()), false)
})

test('secure cuts write one item and never delete a stale selection or document', async t => {
  const items: { data: Record<string, Blob> }[] = []
  let release: () => void
  const clipboardApi = { write: (values: typeof items) => {
    items.push(...values)
    return new Promise<void>(resolve => { release = resolve })
  } }
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: clipboardApi })
  Object.defineProperty(globalThis, 'ClipboardItem', { configurable: true,
    value: class { data: Record<string, Blob>; constructor(data: Record<string, Blob>) { this.data = data } } })
  t.after(() => { Reflect.deleteProperty(navigator, 'clipboard'); Reflect.deleteProperty(globalThis, 'ClipboardItem') })

  for (const change of ['selection', 'document', 'cancel', 'none']) {
    const { view, clipboard, actions } = fixture()
    const write = clipboard.run('cut', axis)
    assert.equal(actions.remove.mock.callCount(), 0)
    if (change === 'selection') view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, 4)))
    if (change === 'document') view.dispatch(view.state.tr.insertText('追記'))
    if (change === 'cancel') clipboard.cancel()
    release!()
    await write
    assert.equal(actions.remove.mock.callCount(), change === 'none' ? 1 : 0)
  }
  assert.equal(items.length, 4)
  assert.deepEqual(Object.keys(items[0].data).sort(), ['text/html', 'text/plain'])
  assert.equal(await items[0].data['text/html'].text(), html)
  assert.equal(await items[0].data['text/plain'].text(), '本文')
})

test('a partial overlap still offers merge warnings while protecting the clipboard and selection', async t => {
  const { view, clipboard, hit } = tableMenu(t, 'A', 'C')
  const { doc, selection } = view.state
  assert.equal(selection.content().size, 0)
  const items = resolveMenu(hit('B'))
  assert.equal(items[0].kind === 'action' && items[0].disabled, true)
  action(items, 'cell-merge').run()
  assert.match(tableFeedback(view.state)!.message, /一部/)
  assert.equal(view.state.doc, doc)
  for (const op of ['copy', 'cut'] as const) {
    await clipboard.run(op)
    const { event, data } = native(op, { 'text/plain': 'keep' })
    clipboard.handleNative(event)
    assert.deepEqual([...data.entries()], [['text/plain', 'keep']])
  }
  const guard = editorClipboardGuard.props.handlePaste!.bind(editorClipboardGuard)
  assert.equal(guard(view, native('paste').event, new Slice(Fragment.from(schema.text('new')), 0, 0)), true)
})
