import assert from 'node:assert/strict'
import { mock, test } from 'node:test'
import { undo, undoDepth } from 'prosemirror-history'
import { NodeSelection, TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { docToBody } from '../src/editor/adapter.ts'
import { EditorClipboard } from '../src/editor/editorClipboard.ts'
import { applyTableDetails, editorTarget, otherTableIds, readTableDetails, registerEditorMenu, type BlockTarget } from '../src/editor/editorMenuTarget.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { tableAxisActions } from '../src/editor/tableAxis.ts'
import { tableFeedback } from '../src/editor/tableFeedback.ts'
import { tableIndex } from '../src/editor/tableModel.ts'
import { resolveMenu } from '../src/reader/menuStack.ts'
import type { TableDetails } from '../src/reader/tableDetails.ts'
import type { EditableBody, HeaderPosition, TableCell, TableNode } from '../src/reader/types.ts'

function cell(text: string, colspan = 1): TableCell<true> {
  return { type: 'table_cell', key: newKey(), ...(colspan > 1 && { colspan }),
    children: [{ type: 'text', key: newKey(), text }] }
}

function fixture(position: HeaderPosition = 'none') {
  const image = { type: 'inline_image' as const, key: newKey(), image_key: '019b2a41-72c4-7000-8000-123456789abc',
    viewer_enabled: true, alt: '画像', element_description: '' }
  const first = cell('左上', 2)
  const second = cell('セルの文字')
  const imageCell: TableCell<true> = { type: 'table_cell', key: newKey(), children: [image] }
  const table: TableNode<true> = {
    type: 'table', header: { metadata: { key: newKey(), id: 'original', display_name: '元の表' },
      settings: position === 'none' ? {} : { header_position: position } },
    body: { rows: [
      { type: 'table_row', key: newKey(), cols: [first, { type: 'dummy', count: 1 }] },
      { type: 'table_row', key: newKey(), cols: [second, imageCell] },
    ] },
  }
  const other: TableNode<true> = { type: 'table', header: { metadata: { key: newKey(), id: 'other' }, settings: {} },
    body: { rows: [] } }
  const initial: EditableBody = { schema_version: 9, 'doc-root': { type: 'section', anchor: newKey(),
    heading: { level: 1, title: '本文' }, children: [table, other] } }
  let state = createEditorState(initial)
  let pos = -1
  state.doc.descendants((node, at) => { if (node.type === schema.nodes.table && pos === -1) pos = at })
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  dispatch(state.tr.setSelection(NodeSelection.create(state.doc, pos)))
  const target = (): BlockTarget => ({ pos, node: state.doc.nodeAt(pos)!, doc: state.doc })
  return { initial, pos, first, second, image, imageCell, dispatch, target, get state() { return state },
    get body() { return docToBody(state.doc) }, get table() { return docToBody(state.doc)['doc-root'].children[0] as TableNode<true> } }
}

const change: TableDetails = { id: 'moon_9', displayName: '新しい表', description: '説明\n2行目', headerPosition: 'first_column' }

test('one apply sets the v9 metadata and header, splits a body span and is undone in one step', () => {
  const edit = fixture()
  assert.deepEqual([...otherTableIds(edit.state.doc, edit.pos)], ['other'])
  assert.equal(applyTableDetails(edit.state, edit.target(), { ...change, id: 'other' }, edit.dispatch), false)
  assert.equal(undoDepth(edit.state), 0)
  assert.equal(applyTableDetails(edit.state, edit.target(), change, edit.dispatch), true)
  assert.deepEqual(readTableDetails(edit.target().node), change)
  assert.equal(edit.table.header.metadata.key, (edit.initial['doc-root'].children[0] as TableNode<true>).header.metadata.key)
  assert.equal(edit.table.header.settings.header_position, 'first_column')
  const firstRow = edit.table.body.rows[0].cols
  assert.equal(firstRow.length, 2)
  assert.equal(firstRow[0].type === 'table_cell' && firstRow[0].key, edit.first.key)
  assert.equal(firstRow[1].type, 'table_cell')
  assert.deepEqual(edit.table.body.rows[1].cols[1], edit.imageCell)
  assert.equal(undoDepth(edit.state), 1)
  assert.equal(undo(edit.state, edit.dispatch), true)
  assert.deepEqual(edit.body, edit.initial)
})

test('blocked header boundary preserves the warning and leaves all settings unapplied', () => {
  const edit = fixture('first_row')
  assert.equal(applyTableDetails(edit.state, edit.target(), change, edit.dispatch), true)
  assert.match(tableFeedback(edit.state)?.message ?? '', /結合されたヘッダセル/)
  assert.deepEqual(edit.body, edit.initial)
  assert.equal(undoDepth(edit.state), 0)
  const oldTarget = edit.target()
  assert.equal(applyTableDetails(edit.state, edit.target(), { ...change, headerPosition: 'first_row' }, edit.dispatch), true)
  assert.equal(readTableDetails(edit.target().node).id, change.id)
  assert.equal(applyTableDetails(edit.state, oldTarget, change, edit.dispatch), false)
  const clear: TableDetails = { id: '', displayName: '', description: '', headerPosition: 'first_row' }
  assert.equal(applyTableDetails(edit.state, edit.target(), clear, edit.dispatch), true)
  assert.deepEqual(readTableDetails(edit.target().node), clear)
  assert.deepEqual(edit.table.header.metadata, { key: oldTarget.node.attrs.anchor })
})

test('the image menu offers both image and table settings and the cell menu cannot split paragraphs', t => {
  const edit = fixture()
  const table = edit.target().node
  const grid = tableIndex(table)
  function cellPos(key: string) {
    const owner = grid.owners.find(owner => owner.cell.attrs.key === key)!
    return edit.pos + grid.offsets.get(owner)!
  }
  const imagePos = cellPos(edit.imageCell.key)
  const textPos = cellPos(edit.second.key)

  // The DOM positions are the content boundaries used by the real delegated menu.
  class ElementStub {
    childNodes: ElementStub[] = []
    readonly tag: string
    readonly pos: number
    readonly parentNode?: ElementStub
    constructor(tag: string, pos: number, parentNode?: ElementStub) {
      this.tag = tag
      this.pos = pos
      this.parentNode = parentNode
      parentNode?.childNodes.push(this)
    }
    get parentElement(): ElementStub | null { return this.parentNode ?? null }
    matches(selector: string) { return selector.split(', ').includes(this.tag) }
    closest(selector: string): ElementStub | null {
      return this.matches(selector) ? this : this.parentElement?.closest(selector) ?? null
    }
  }
  const dom = new ElementStub('body', edit.pos)
  const wrapper = new ElementStub('.reader-table', edit.pos + 1, dom)
  const imageCell = new ElementStub('td', imagePos + 1, wrapper)
  const imageElement = new ElementStub('.editor-image', imagePos + 1, imageCell)
  const textCell = new ElementStub('td', textPos + 1, wrapper)
  const view = {
    dom, get state() { return edit.state }, dispatch: edit.dispatch, focus: mock.fn(),
    posAtDOM: (node: ElementStub, offset: number) => node === wrapper ? node.childNodes[offset]?.pos ?? node.pos : node.pos,
  } as unknown as EditorView
  const clipboard = new EditorClipboard(view, tableAxisActions, () => {})
  const openImage = mock.fn()
  const openTable = mock.fn()
  t.after(registerEditorMenu(view, tableAxisActions, clipboard, () => {}, undefined, undefined, openImage, openTable))
  const imageHit = { element: imageElement as unknown as Element, x: 0, y: 0, keyboard: false }
  const target = editorTarget(view, imageHit, tableAxisActions)!
  assert.ok(target.state.selection instanceof NodeSelection)
  assert.equal(target.state.selection.node.type, schema.nodes.inline_image)
  assert.equal(target.state.selection.node.attrs.key, edit.image.key)
  assert.equal(target.table?.node, table)
  edit.dispatch(edit.state.tr.setSelection(target.state.selection))
  for (const [id, callback] of [['image-settings', openImage], ['table-settings', openTable]] as const) {
    const action = resolveMenu(imageHit).find(item => item.kind === 'action' && item.id === id)
    assert.ok(action?.kind === 'action' && !action.disabled)
    action.run()
    assert.equal(callback.mock.callCount(), 1)
  }
  edit.dispatch(edit.state.tr.setSelection(TextSelection.create(edit.state.doc, textPos + 3)))
  const items = resolveMenu({ element: textCell as unknown as Element, x: 0, y: 0, keyboard: true })
  assert.ok(!items.some(item => item.kind === 'action' && item.id === 'cell-paragraph-split'))
  const settings = items.find(item => item.kind === 'action' && item.id === 'table-settings')
  assert.ok(settings?.kind === 'action' && !settings.disabled)
  settings.run()
  assert.equal(openTable.mock.callCount(), 2)
  assert.deepEqual(edit.table.body.rows[1].cols[0], edit.second)
})
