import assert from 'node:assert/strict'
import { mock, test } from 'node:test'
import { Fragment, Slice } from 'prosemirror-model'
import { EditorState, TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { EditorClipboard, editorClipboardGuard } from '../src/editor/editorClipboard.ts'
import { editorMenuItems, validateEditorMenu } from '../src/editor/editorMenuConfig.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'
import { schema } from '../src/editor/schema.ts'
import type { TableAxisActions } from '../src/editor/tableAxisActions.ts'

const html = '<p data-pm-slice="1 1 []"><strong><a href="https://example.org">本文</a></strong></p>'
const target = { tablePos: 2, tableAnchor: 'table', cellKey: 'outside-selection' }
const axis = { target, axis: 'column' } as const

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

test('editor configuration validates the command, section/item identity and conditions', () => {
  const section = { id: 'fmt', items: [{ id: 'weight', command: 'bold' }] }
  assert.deepEqual(validateEditorMenu([section])[0].items[0].command, 'bold')
  for (const invalid of [[section, section], [{ ...section, id: 'weight' }], [{ ...section, when: 'tab' }],
    [{ ...section, items: [{ id: 'i', command: 'typo' }] }],
    [{ ...section, items: [{ id: 'i', command: 'cut', enabledWhen: 'typo' }] }]]) {
    assert.throws(() => validateEditorMenu(invalid))
  }
  const bind = () => ({ run() {} })
  const body = editorMenuItems('body', false, bind)
  assert.ok(body.every(item => item.kind !== 'submenu'))
  assert.equal(body[0].kind === 'action' && body[0].disabled, true)
  const table = [...editorMenuItems('body', true, bind), ...editorMenuItems('cell', true, bind)]
  assert.deepEqual(table.filter(item => item.kind === 'submenu').map(item => item.label), ['行の操作', '列の操作'])
  assert.deepEqual(table.filter(item => item.kind === 'action').map(item => item.label),
    ['コピー', '切り取り', '貼り付け', '書式なし貼り付け', '太字', '斜体', '傍点', '小字', '打ち消し線'])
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

test('a rectangle crossing a merged cell cannot overwrite the clipboard or be replaced on native paste', async () => {
  const n = schema.nodes
  const cell = (text: string, rowspan = 1) => n.table_cell.create({ rowspan }, schema.text(text))
  const table = n.table.create(null, n.table_body.create(null, [
    n.table_row.create(null, [cell('A'), cell('B', 2), cell('C')]), n.table_row.create(null, [cell('D'), cell('E')]),
  ]))
  const doc = n.doc.create(null, n.root_section.create(null, [n.root_heading.create(), table]))
  const cells: number[] = []
  doc.descendants((node, pos) => { if (node.type === n.table_cell) cells.push(pos + 1) })
  const selection = TableRangeSelection.between(doc.resolve(cells[0]), doc.resolve(cells[2]))
  assert.ok(selection)
  const view = { state: EditorState.create({ doc, selection }) } as EditorView
  const clipboard = new EditorClipboard(view, fixture().actions, () => {})
  for (const op of ['copy', 'cut'] as const) {
    await clipboard.run(op)
    const { event, data } = native(op, { 'text/plain': 'keep' })
    clipboard.handleNative(event)
    assert.deepEqual([...data.entries()], [['text/plain', 'keep']])
  }
  const guard = editorClipboardGuard.props.handlePaste!.bind(editorClipboardGuard)
  assert.equal(guard(view, native('paste').event, new Slice(Fragment.from(schema.text('new')), 0, 0)), true)
})
