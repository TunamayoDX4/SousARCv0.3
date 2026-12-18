import assert from 'node:assert/strict'
import { test, type TestContext } from 'node:test'
import { GapCursor } from 'prosemirror-gapcursor'
import { redo, redoDepth, undo, undoDepth } from 'prosemirror-history'
import { TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { listCommand } from '../src/editor/commands.ts'
import { editorTabPlugin } from '../src/editor/editorTab.ts'
import { newKey } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'
import type { BlockNode, EditableBody, TableCell } from '../src/reader/types.ts'

type Block = BlockNode<true>
const text = (value: string) => ({ type: 'text' as const, key: newKey(), text: value })
const paragraph = (value: string): Extract<Block, { type: 'paragraph' }> => ({ type: 'paragraph', key: newKey(), children: [text(value)] })
const rule = (): Block => ({ type: 'horizontal_rule', key: newKey() })
const list = (ordered: boolean, ...items: Block[][]): Block => ({ type: 'list', key: newKey(), ordered,
  children: items.map(children => ({ type: 'list_item', key: newKey(), children })),
})

function mergedTable(): Block {
  function cell(value: string, rowspan = 1, colspan = 1): TableCell<true> {
    return { type: 'table_cell', key: newKey(), rowspan, colspan, children: [paragraph(value)] }
  }
  return { type: 'table', header: { metadata: { key: newKey(), display_name: '表題' }, settings: { header_position: 'first_column' } },
    body: { rows: [
      { type: 'table_row', key: newKey(), cols: [cell('A', 2), cell('B', 2, 2), { type: 'dummy', count: 1 }] },
      { type: 'table_row', key: newKey(), cols: [{ type: 'dummy', count: 3 }] },
      { type: 'table_row', key: newKey(), cols: [cell('C'), cell('D'), cell('E')] },
    ] },
  }
}

function editor(t: TestContext, ...children: Block[]) {
  const body: EditableBody = { schema_version: 9, 'doc-root': { type: 'section', anchor: newKey(),
    heading: { level: 1, title: 'Root' }, children,
  } }
  let state = createEditorState(body)
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  const document = new EventTarget()
  const dom = Object.assign(new EventTarget(), { ownerDocument: document })
  const view = { get state() { return state }, dispatch, composing: false, editable: true, dom }
  const pmView = view as unknown as EditorView
  const hooks = editorTabPlugin.spec.view!(pmView)
  t.after(() => hooks.destroy!())

  function pos(type: string, nth = 0) {
    let result = -1
    state.doc.descendants((node, position) => { if (node.type.name === type && nth-- === 0) result = position })
    assert.notEqual(result, -1, type)
    return result
  }

  function key(key: string, props: Partial<KeyboardEvent> = {}, { reachesEditor = true, endsComposition = false } = {}) {
    // Model the DOM capture phase, plugin handlers and ProseMirror's own Escape capture.
    const event = Object.assign(new Event('keydown', { cancelable: true }), {
      key, keyCode: key === 'Tab' ? 9 : key === 'Escape' ? 27 : 0, ...props,
    }) as KeyboardEvent
    dom.dispatchEvent(event)
    if (endsComposition) view.composing = false
    if (reachesEditor && !event.defaultPrevented) {
      const handled = state.plugins.some(p => p.props.handleDOMEvents?.keydown?.call(p, pmView, event))
      if (!handled && view.editable && !view.composing &&
          (state.plugins.some(p => p.props.handleKeyDown?.call(p, pmView, event)) || event.keyCode === 27)) {
        event.preventDefault()
      }
    }
    return event
  }

  return {
    view, dispatch, document, pos, key,
    get state() { return state },
    select(type: string, nth = 0) { dispatch(state.tr.setSelection(TextSelection.create(state.doc, pos(type, nth) + (type === 'table_cell' || type === 'table_header' ? 2 : 1)))) },
    tab(shiftKey = false) { return key('Tab', { shiftKey }).defaultPrevented },
    interrupt(type: 'blur' | 'compositionstart' | 'beforeinput') {
      const handle = editorTabPlugin.props.handleDOMEvents![type]!
      handle.call(editorTabPlugin, pmView, new Event(type) as FocusEvent & CompositionEvent & InputEvent)
    },
  }
}

test('Tab and Shift+Tab leave ordinary body selections and gaps unchanged', t => {
  const e = editor(t, paragraph('body'), { type: 'quote', key: newKey(), children: [paragraph('quote')] },
    list(false, [paragraph('first')], [rule(), rule()]))
  for (const [type, nth] of [['root_heading', 0], ['paragraph', 0], ['paragraph', 1]] as const) {
    e.select(type, nth)
    const original = e.state
    assert.equal(e.tab(), true)
    assert.equal(e.tab(true), true)
    assert.equal(e.state, original)
  }
  e.dispatch(e.state.tr.setSelection(new GapCursor(e.state.doc.resolve(e.pos('horizontal_rule', 1)))))
  const gap = e.state
  assert.equal(e.tab(), true)
  assert.equal(e.tab(true), true)
  assert.equal(e.state, gap)
})

test('list depth changes are undoable for both kinds of list', t => {
  for (const ordered of [false, true]) {
    const e = editor(t, list(ordered, [paragraph('first')], [paragraph('second')]))
    e.select('paragraph', 0)
    const first = e.state
    assert.equal(e.tab(), true)
    assert.equal(e.state, first)
    e.select('paragraph', 1)
    const original = e.state.doc
    assert.equal(e.tab(), true)
    assert.equal(e.state.selection.$head.depth, 6)
    assert.equal(e.state.selection.$head.parent.textContent, 'second')
    assert.equal(undo(e.state, e.dispatch), true)
    assert.ok(e.state.doc.eq(original))
    assert.equal(e.tab(), true)
    assert.equal(e.tab(true), true)
    assert.equal(e.state.selection.$head.depth, 4)
    assert.equal(e.state.selection.$head.parent.textContent, 'second')
  }
})

test('Tab sinks a range into an empty child list and Shift+Tab keeps following items in order', t => {
  for (const ordered of [false, true]) {
    const e = editor(t, list(ordered, [paragraph('A'), list(ordered)],
      [paragraph('B')], [paragraph('C')], [paragraph('D')]))
    const anchor = e.pos('paragraph', 2) + 2, head = e.pos('paragraph', 1) + 1
    e.dispatch(e.state.tr.setSelection(TextSelection.create(e.state.doc, anchor, head)))
    const original = e.state
    const [a, b, c, d] = original.doc.child(0).child(1).children
    assert.ok(e.tab())
    const nested = e.state
    const [parent, ...rest] = nested.doc.child(0).child(1).children
    assert.deepEqual(rest, [d])
    assert.equal(parent.attrs.key, a.attrs.key)
    assert.equal(parent.child(1).attrs.key, a.child(1).attrs.key)
    assert.deepEqual(parent.child(1).children, [b, c])
    assert.equal(nested.selection.$anchor.parentOffset, 1)
    assert.equal(nested.selection.$head.parent.textContent, 'B')

    e.select('paragraph', 1)
    assert.ok(e.tab(true))
    const lifted = e.state.doc.child(0).child(1)
    assert.equal(lifted.child(1).attrs.key, b.attrs.key)
    assert.deepEqual(lifted.child(1).child(1).children, [c])
    assert.ok(lifted.child(2).eq(d))
    assert.ok(undo(e.state, e.dispatch) && e.state.doc.eq(nested.doc))
    assert.ok(undo(e.state, e.dispatch) && e.state.doc.eq(original.doc))
    assert.ok(e.state.selection.eq(original.selection))
    assert.ok(redo(e.state, e.dispatch) && e.state.doc.eq(nested.doc))
    // The second edit began after moving the caret to B.
    assert.equal(e.state.selection.$head.parent.textContent, 'B')
    assert.equal(e.state.selection.$head.parentOffset, 0)
  }
})

test('Tab keeps unlike lists separate until the ribbon changes the nested list type', t => {
  const e = editor(t, list(false, [paragraph('A'), list(true, [paragraph('B')])], [paragraph('C')]))
  e.select('paragraph', 2)
  const original = e.state.doc.child(0).child(1)
  assert.ok(e.tab())
  const nested = e.state.doc
  const parent = nested.child(0).child(1).child(0)
  assert.ok(parent.child(1).eq(original.child(0).child(1)))
  assert.equal(parent.child(2).type, original.type)
  assert.ok(listCommand(true)(e.state, e.dispatch))
  const converted = e.state.doc
  const merged = converted.child(0).child(1).child(0)
  assert.equal(merged.childCount, 2)
  assert.equal(merged.child(1).attrs.key, parent.child(1).attrs.key)
  assert.deepEqual(merged.child(1).children, [parent.child(1).child(0), original.child(1)])
  assert.ok(listCommand(false)(e.state, e.dispatch))
  assert.ok(undo(e.state, e.dispatch) && e.state.doc.eq(converted))
  assert.ok(undo(e.state, e.dispatch) && e.state.doc.eq(nested))
})

test('Tab visits merged owners in order inside lists, without edits at either edge or in the caption', t => {
  const e = editor(t, list(false, [paragraph('first')], [mergedTable()]))
  e.select('caption')
  const caption = e.state
  assert.equal(e.tab(), true)
  assert.equal(e.tab(true), true)
  assert.equal(e.state, caption)

  e.select('table_header')
  const first = e.state
  assert.equal(e.tab(true), true)
  assert.equal(e.state, first)
  for (const value of ['B', 'C', 'D', 'E']) {
    assert.equal(e.tab(), true)
    assert.equal(e.state.selection.$head.parent.textContent, value)
    assert.equal(e.state.selection.$head.parentOffset, 0)
  }
  const last = e.state
  assert.equal(e.tab(), true)
  assert.equal(e.state, last)
  for (const value of ['D', 'C', 'B', 'A']) {
    assert.equal(e.tab(true), true)
    assert.equal(e.state.selection.$head.parent.textContent, value)
  }
  assert.equal(e.state.doc, first.doc)
  assert.equal(undoDepth(e.state), 0)
  assert.equal(redoDepth(e.state), 0)
})

test('a table range moves from its head in either direction and stays selected when blocked', t => {
  const e = editor(t, mergedTable())
  function range(anchor: number, head: number) {
    const doc = e.state.doc
    const selection = TableRangeSelection.between(doc.resolve(anchor + 1), doc.resolve(head + 1))
    assert.ok(selection)
    e.dispatch(e.state.tr.setSelection(selection))
  }
  range(e.pos('table_header'), e.pos('table_cell', 1)) // A to D
  assert.equal(e.tab(), true)
  assert.equal(e.state.selection.$head.parent.textContent, 'E')
  range(e.pos('table_cell', 2), e.pos('table_cell')) // E to B
  assert.equal(e.tab(true), true)
  assert.equal(e.state.selection.$head.parent.textContent, 'A')
  range(e.pos('table_cell', 2), e.pos('table_header')) // E to A
  const atEdge = e.state
  assert.equal(e.tab(true), true)
  assert.equal(e.state, atEdge)
})

test('Escape bypasses cell movement once and leaves the table selection intact', t => {
  const e = editor(t, mergedTable())
  e.select('table_header', 1)
  const original = e.state
  e.key('Escape')
  assert.equal(e.tab(), false)
  assert.equal(e.state, original)
  assert.equal(e.tab(), true)
  assert.equal(e.state.selection.$head.parent.textContent, 'D')
})

test('Escape allows one Tab within two seconds, including when Shift is pressed separately', t => {
  let now = 10000
  t.mock.method(Date, 'now', () => now)
  const e = editor(t, paragraph('body'))
  const original = e.state
  assert.equal(e.key('Escape').defaultPrevented, true)
  now += 2000
  assert.equal(e.key('Shift', { shiftKey: true }).defaultPrevented, false)
  assert.equal(e.tab(true), false)
  assert.equal(e.tab(), true)

  e.key('Escape')
  now += 2001
  assert.equal(e.tab(), true)
  e.key('Escape')
  assert.equal(e.tab(), false)
  assert.equal(e.tab(true), true)
  assert.equal(e.state, original)
})

test('other keys, focus loss, composition and pointers cancel Escape', t => {
  const e = editor(t, paragraph('body'))
  const interruptions = [
    () => e.key('x'),
    () => e.key('Process', { keyCode: 229 }),
    () => e.key('Tab', {}, { reachesEditor: false }),
    () => e.document.dispatchEvent(new Event('pointerdown')),
    ...(['blur', 'compositionstart', 'beforeinput'] as const).map(type => () => e.interrupt(type)),
  ]
  for (const interrupt of interruptions) {
    e.key('Escape')
    interrupt()
    assert.equal(e.tab(), true)
  }
})

test('an Escape consumed by other UI or held after consumption does not allow Tab', t => {
  const e = editor(t, paragraph('body'))
  e.key('Escape', {}, { reachesEditor: false })
  e.key('Escape', { repeat: true })
  assert.equal(e.tab(), true)
  e.view.dom.addEventListener('keydown', event => event.preventDefault(), { once: true })
  assert.equal(e.key('Escape').defaultPrevented, true)
  assert.equal(e.tab(), true)
})

test('read-only views, IME and Ctrl/Meta/Alt leave Tab untouched even inside a list', t => {
  const e = editor(t, list(true, [paragraph('first')], [paragraph('second')]))
  e.select('paragraph', 1)
  const original = e.state
  for (const props of [{ isComposing: true }, { keyCode: 229 }, { ctrlKey: true }, { metaKey: true }, { altKey: true }]) {
    assert.equal(e.key('Tab', props).defaultPrevented, false)
  }
  e.view.composing = true
  assert.equal(e.key('Tab', {}, { endsComposition: true }).defaultPrevented, false)
  e.view.editable = false
  assert.equal(e.tab(), false)
  e.key('Escape')
  e.view.editable = true
  assert.equal(e.state, original)
  assert.equal(e.tab(), true)
})

test('Tab reaches an image-only cell and returns from its image or trailing gap', t => {
  const table: Block = {
    type: 'table', header: { metadata: { key: newKey() }, settings: {} }, body: { rows: [
      { type: 'table_row', key: newKey(), cols: [
        { type: 'table_cell', key: newKey(), children: [paragraph('A'), paragraph('A2')] },
        { type: 'table_cell', key: newKey(), children: [
          { type: 'image', key: newKey(), image_key: 'asset', alt: '', element_description: '', viewer_enabled: true },
        ] },
        { type: 'table_cell', key: newKey(), children: [paragraph('B')] },
      ] },
    ] },
  }
  const e = editor(t, table)
  e.select('paragraph', 1)
  const original = e.state.doc
  assert.ok(e.tab())
  assert.equal(e.state.selection.toJSON().type, 'node')
  assert.equal(e.state.doc.nodeAt(e.state.selection.from)?.type.name, 'image')
  assert.ok(e.tab())
  assert.equal(e.state.selection.$head.parent.textContent, 'B')
  assert.ok(e.tab(true))
  assert.equal(e.state.selection.toJSON().type, 'node')
  e.dispatch(e.state.tr.setSelection(new GapCursor(e.state.doc.resolve(e.state.selection.to))))
  assert.ok(e.tab(true))
  assert.equal(e.state.selection.$head.parent.textContent, 'A')
  assert.equal(e.state.doc, original)
  assert.equal(undoDepth(e.state), 0)
})
