import assert from 'node:assert/strict'
import { test } from 'node:test'
import { GapCursor } from 'prosemirror-gapcursor'
import { history, redo, redoDepth, undo, undoDepth } from 'prosemirror-history'
import type { Mark, Node as PMNode, NodeType } from 'prosemirror-model'
import { EditorState, NodeSelection, TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { blockCursorPlugin } from '../src/editor/blockCursor.ts'
import { deleteBlock } from '../src/editor/blockDeletion.ts'
import { insertRule } from '../src/editor/commands.ts'
import { editorInputPlugin } from '../src/editor/editorInput.ts'
import { identityPlugin } from '../src/editor/identity.ts'
import { listTreePlugin } from '../src/editor/listTree.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { blankRow, makeTable } from '../src/editor/tableModel.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'
import { createTablePointerPlugin } from '../src/editor/tablePointer.ts'

const n = schema.nodes
const props = editorInputPlugin.props
const events = props.handleDOMEvents!
const txt = (s: string, marks?: readonly Mark[]) => schema.text(s, marks)
const br = () => n.hard_break.create()
const p = (...nodes: PMNode[]) => n.paragraph.create(null, nodes)
const item = (...blocks: PMNode[]) => n.list_item.create(null, blocks)
const enterEvent = (options: Partial<KeyboardEvent> = {}) =>
  ({ key: 'Enter', keyCode: 13, shiftKey: false, getModifierState: () => false, ...options }) as KeyboardEvent

function editor(...children: PMNode[]) {
  const doc = n.doc.create(null, n.root_section.create(null, [n.root_heading.create(null, txt('Root')), ...children]))
  let state = EditorState.create({ doc, plugins: [history(), listTreePlugin, identityPlugin, blockCursorPlugin, editorInputPlugin] })
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  dispatch(state.tr.setNodeAttribute(0, 'anchor', newKey()).setMeta('addToHistory', false))
  const view = { get state() { return state }, dispatch, composing: false, editable: true, focus() {} } as EditorView
  function position(type: NodeType, nth = 0) {
    let found = -1
    state.doc.descendants((node, pos) => { if (node.type === type && nth-- === 0) found = pos })
    assert.notEqual(found, -1, type.name)
    return found
  }
  function select(type: NodeType, offset: number, nth = 0) {
    dispatch(state.tr.setSelection(TextSelection.create(state.doc, position(type, nth) + 1 + offset)))
  }
  function key(options: Partial<KeyboardEvent> = {}) {
    const event = enterEvent(options)
    return events.keydown!.call(editorInputPlugin, view, event) || props.handleKeyDown!.call(editorInputPlugin, view, event)
  }
  function beforeinput(inputType: string, options: Partial<InputEvent> = {}) {
    const event = Object.assign(new Event('beforeinput', { cancelable: true }), { inputType }, options) as InputEvent
    events.beforeinput!.call(editorInputPlugin, view, event)
    return event.defaultPrevented
  }
  return { view, dispatch, position, select, key, beforeinput,
    backspace(options: Partial<KeyboardEvent> = {}) { return key({ key: 'Backspace', keyCode: 8, ...options }) },
    get state() { return state }, get root() { return state.doc.child(0) },
    get cursor() { return state.selection.$from },
    get blocks() { return state.doc.child(0).children.slice(1) },
    type(text: string) { dispatch(state.tr.insertText(text)) },
    gap(pos: number) { dispatch(state.tr.setSelection(new GapCursor(state.doc.resolve(pos)))) },
    range(from: number, to: number) { dispatch(state.tr.setSelection(TextSelection.create(state.doc, from, to))) },
  }
}

test('Shift+Enter inserts a hard break with the active marks, including stored marks', () => {
  const strong = schema.marks.strong.create({ key: newKey(), depth: 0 })
  const e = editor(p(txt('ab', [strong]), txt('cd')))
  e.select(n.paragraph, 2)
  assert.ok(e.key({ shiftKey: true }))
  assert.equal(e.blocks[0].child(1).type, n.hard_break)
  assert.ok(strong.isInSet(e.blocks[0].child(1).marks))
  e.type('x')
  assert.equal(e.blocks[0].textContent, 'ab\nxcd')
  assert.ok(strong.isInSet(e.cursor.nodeBefore!.marks))
  e.dispatch(e.state.tr.setStoredMarks([]))
  assert.ok(e.key({ shiftKey: true }))
  assert.equal(e.cursor.nodeBefore!.type, n.hard_break)
  assert.ok(!strong.isInSet(e.cursor.nodeBefore!.marks))
})

test('Enter splits a quoted paragraph at the caret and retains its existing breaks and whitespace', () => {
  const quote = n.quote.create(null, p(txt('左'), br(), txt(' \t　'), br(), txt('右'), br(), txt('末')))
  for (const offset of [2, 3, 5]) {
    const e = editor(quote)
    const key = e.blocks[0].child(0).attrs.key
    e.select(n.paragraph, offset)
    assert.ok(e.key())
    const text = quote.child(0).textContent
    assert.deepEqual(e.blocks[0].children.map(node => node.textContent), [text.slice(0, offset), text.slice(offset)])
    assert.equal(e.blocks[0].child(0).attrs.key, key)
    assert.equal(e.cursor.parent, e.blocks[0].child(1))
    assert.equal(e.cursor.parentOffset, 0)
  }
  const e = editor(p(txt('折り返しの長い本文'.repeat(30))))
  e.select(n.paragraph, 50)
  assert.ok(e.key({ shiftKey: true }))
  assert.equal(e.blocks.length, 1)
  assert.equal(e.cursor.nodeBefore!.type, n.hard_break)
  assert.ok(e.key())
  assert.equal(e.blocks.length, 2)
})

test('sibling paragraph selections replace in one edit, preserving the first key and the trailing text', () => {
  for (const shiftKey of [false, true]) {
    const e = editor(p(txt('abc')), p(txt('del')), p(txt('xyz')))
    const original = e.state.doc
    e.range(e.position(n.paragraph) + 2, e.position(n.paragraph, 2) + 2)
    const selection = e.state.selection
    assert.ok(e.key({ shiftKey }))
    assert.deepEqual(e.blocks.map(node => node.textContent), shiftKey ? ['a\nyz'] : ['a', 'yz'])
    assert.equal(e.blocks[0].attrs.key, original.child(0).child(1).attrs.key)
    assert.equal(e.cursor.parentOffset, shiftKey ? 2 : 0)
    assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(original))
    assert.ok(e.state.selection.eq(selection))
  }
})

test('Shift+Enter keeps the list item and Enter preserves whitespace and breaks', () => {
  const e = editor(n.ordered_list.create(null, item(p(txt('項目')))))
  e.select(n.paragraph, 2)
  assert.ok(e.key({ shiftKey: true }))
  assert.equal(e.cursor.nodeBefore!.type, n.hard_break)
  e.type('続き')
  assert.ok(e.key())
  assert.equal(e.blocks[0].childCount, 2)
  assert.equal(e.blocks[0].child(0).textContent, '項目\n続き')
  assert.equal(e.cursor.parent, e.blocks[0].child(1).child(0))
  assert.ok(e.key({ shiftKey: true }))
  assert.equal(e.blocks[0].childCount, 2)
  assert.equal(e.cursor.parent.textContent, '\n')
  e.type(' \t')
  assert.ok(e.key())
  assert.deepEqual(e.blocks[0].children.map(node => node.textContent), ['項目\n続き', '\n \t', ''])
  assert.equal(e.cursor.parent, e.blocks[0].child(2).firstChild)
  assert.equal(e.cursor.parent.content.size, 0)
})

test('list splits carry trailing blocks with the suffix', () => {
  const e = editor(n.bullet_list.create(null, item(p(txt('a'), br(), br(), txt('b')), p(txt('c')))))
  e.select(n.paragraph, 2)
  assert.ok(e.key())
  assert.deepEqual(e.blocks[0].children.map(i => i.children.map(p => p.textContent)), [['a\n'], ['\nb', 'c']])
  e.select(n.paragraph, 0, 1)
  assert.ok(e.key())
  assert.deepEqual(e.blocks[0].children.map(i => i.children.map(p => p.textContent)), [['a\n'], [''], ['\nb', 'c']])
})

test('Enter splits a blank-looking list item without losing an empty SSDF leaf, break or space', () => {
  const empty = n.empty_inline.create(null, null, [schema.marks.text_key.create({ key: newKey() })])
  const e = editor(n.bullet_list.create(null, [item(p(txt('上'))), item(p(br(), empty, txt('　'))), item(p(txt('下')))]))
  e.select(n.paragraph, 2, 1)
  assert.ok(e.key())
  assert.deepEqual(e.blocks[0].children.map(node => node.textContent), ['上', '\n', '　', '下'])
  assert.ok(e.blocks[0].child(1).child(0).child(1).eq(empty))
  assert.equal(e.cursor.parent, e.blocks[0].child(2).firstChild)
  assert.equal(e.cursor.parentOffset, 0)
})

test('Enter adds a sibling even on empty nested items, one undo step per press', () => {
  for (const type of [n.bullet_list, n.ordered_list]) {
    const list = type.create(null, [item(p()), item(p(txt('後')))])
    for (const nested of [false, true]) {
      const e = editor(nested ? n.ordered_list.create(null, item(p(txt('外')), list)) : list)
      e.select(n.paragraph, 0, nested ? 1 : 0)
      const before = e.state
      assert.ok(e.key())
      const first = e.state
      assert.ok(e.beforeinput('insertParagraph'))
      assert.ok(e.key())
      assert.deepEqual(e.cursor.node(-2).children.map(child => child.textContent), ['', '', '', '後'])
      assert.equal(e.cursor.node(-2).type, type)
      assert.equal(e.cursor.depth, before.selection.$from.depth)
      assert.equal(e.cursor.index(-2), 2)
      assert.equal(undoDepth(e.state), 2)
      const second = e.state
      for (const state of [first, before]) {
        assert.ok(undo(e.state, e.dispatch))
        assert.ok(e.state.doc.eq(state.doc))
        assert.ok(e.state.selection.eq(state.selection))
      }
      for (const state of [first, second]) {
        assert.ok(redo(e.state, e.dispatch))
        assert.ok(e.state.doc.eq(state.doc))
        assert.ok(e.state.selection.eq(state.selection))
      }
    }
  }
})

test('Enter leaves child lists on the original item at the body end, but splits them off mid-text', () => {
  for (const type of [n.bullet_list, n.ordered_list]) {
    const children = [n.ordered_list.create(null, item(p(txt('D')))), n.bullet_list.create(null, item(p(txt('E'))))]
    for (const body of [p(), p(txt('AB'))]) {
      const e = editor(type.create(null, [item(body, ...children), item(p(txt('F')))]))
      e.select(n.paragraph, body.content.size)
      const original = e.blocks[0]
      assert.ok(e.beforeinput('insertParagraph'))
      const list = e.blocks[0]
      assert.ok(list.child(0).eq(original.child(0)))
      assert.ok(list.child(2).eq(original.child(1)))
      assert.equal(list.child(1).childCount, 1)
      assert.equal(e.cursor.parent, list.child(1).firstChild)
      assert.equal(e.cursor.parent.content.size, 0)
      assert.ok(undo(e.state, e.dispatch))
      assert.ok(e.blocks[0].eq(original))
    }
    const middle = editor(type.create(null, item(p(txt('AB')), ...children)))
    middle.select(n.paragraph, 1)
    assert.ok(middle.key())
    assert.deepEqual(middle.blocks[0].children.map(i => i.children.map(b => b.textContent)), [['A'], ['B', 'D', 'E']])
    assert.equal(middle.cursor.parentOffset, 0)
  }
})

test('Enter at the start, middle, or end of either heading puts the suffix in its section body', () => {
  for (const type of [n.heading, n.root_heading]) {
    for (const offset of [0, 2, 4]) {
      const e = editor(n.section.create(null, [n.heading.create(null, txt('Part')), p(txt('Next'))]))
      e.select(type, offset)
      const source = e.cursor.parent.textContent
      const anchor = e.cursor.node(-1).attrs.anchor
      const before = e.state
      assert.ok(e.key({ shiftKey: true }))
      assert.equal(e.state, before)
      assert.ok(e.key())
      assert.equal(e.cursor.parent.type, n.paragraph)
      assert.equal(e.cursor.parentOffset, 0)
      assert.equal(e.cursor.node(-1).attrs.anchor, anchor)
      assert.equal(e.cursor.node(-1).child(0).textContent, source.slice(0, offset))
      assert.equal(e.cursor.parent.textContent, source.slice(offset))
    }
  }
})

test('Backspace removes an empty heading through a keyed paragraph and keeps the section body', () => {
  const anchor = newKey()
  const e = editor(p(txt('前')), n.section.create({ anchor }, [n.heading.create(null, txt('節')), p(txt('節の本文'))]))
  const heading = e.position(n.heading)
  e.range(heading + 1, heading + 2)
  assert.equal(e.backspace(), false)
  e.dispatch(e.state.tr.deleteSelection())
  const section = e.state.doc
  const caret = e.state.selection
  const body = e.blocks[1].child(1)

  assert.ok(e.backspace())
  assert.equal(e.blocks[1].type, n.paragraph)
  assert.equal(e.blocks[1].attrs.key, anchor)
  assert.equal(e.blocks[1].content.size, 0)
  assert.ok(e.blocks[2].eq(body))
  assert.equal(e.cursor.parent, e.blocks[1])
  const withParagraph = e.state.doc

  assert.ok(e.backspace())
  assert.deepEqual(e.blocks.map(node => node.textContent), ['前', '節の本文'])
  assert.equal(e.cursor.parent, e.blocks[0])
  assert.equal(e.cursor.parentOffset, 1)
  assert.ok(undo(e.state, e.dispatch))
  assert.ok(e.state.doc.eq(withParagraph))
  assert.equal(e.cursor.parent, e.blocks[1])
  assert.ok(undo(e.state, e.dispatch))
  assert.ok(e.state.doc.eq(section))
  assert.ok(e.state.selection.eq(caret))
})

test('Backspace removes a middle empty item without splitting its list', () => {
  for (const type of [n.bullet_list, n.ordered_list]) {
    const e = editor(type.create(null, [item(p(txt('前'))), item(p()), item(p(txt('後')))]))
    e.select(n.paragraph, 0, 1)
    const { doc, selection } = e.state
    const original = e.blocks[0]
    assert.ok(e.backspace())
    assert.equal(e.blocks.length, 1)
    const list = e.blocks[0]
    assert.equal(list.type, type)
    assert.equal(list.attrs.key, original.attrs.key)
    assert.deepEqual(list.children, [original.child(0), original.child(2)])
    assert.equal(e.cursor.parent, list.child(0).child(0))
    assert.equal(e.cursor.parentOffset, 1)
    assert.equal(undoDepth(e.state), 1)
    const after = e.state.doc
    assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(doc))
    assert.ok(e.state.selection.eq(selection))
    assert.ok(redo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(after))
  }
})

test('Backspace from a middle empty item skips a preceding rule when returning to text', () => {
  const e = editor(n.quote.create(null, n.bullet_list.create(null, [
    item(p(txt('前'))), item(n.horizontal_rule.create()), item(p()), item(p(txt('後'))),
  ])))
  e.select(n.paragraph, 0, 1)
  const list = e.blocks[0].firstChild!
  assert.ok(e.backspace())
  assert.equal(e.blocks[0].childCount, 1)
  assert.deepEqual(e.blocks[0].firstChild!.children, [list.child(0), list.child(1), list.child(3)])
  assert.ok(e.state.selection instanceof TextSelection)
  assert.equal(e.cursor.parent, list.child(0).firstChild)
  assert.equal(e.cursor.parentOffset, 1)
})

test('Backspace makes an empty paragraph at the beginning or end of a top-level list', () => {
  for (const type of [n.bullet_list, n.ordered_list]) {
    for (const atStart of [true, false]) {
      const blank = item(p()), filled = item(p(txt('本文')))
      const e = editor(type.create(null, atStart ? [blank, filled] : [filled, blank]))
      e.select(n.paragraph, 0, atStart ? 0 : 1)
      const emptyParagraph = e.cursor.parent
      assert.ok(e.backspace())
      assert.deepEqual(e.blocks.map(node => node.type), atStart ? [n.paragraph, type] : [type, n.paragraph])
      assert.ok(e.cursor.parent.eq(emptyParagraph))
      assert.equal(e.cursor.parentOffset, 0)
    }
  }
})

test('Backspace rejoins lists at the last body paragraph even when the earlier list ends in code', () => {
  const list = n.ordered_list.create(null, [item(p(txt('前'), br())), item(n.code_block.create(null, txt('code')))])
  const e = editor(list, p(), n.ordered_list.create(null, item(p(txt('後')))))
  e.select(n.paragraph, 0, 1)
  const original = e.state.doc
  assert.ok(e.backspace())
  assert.equal(e.blocks.length, 1)
  assert.equal(e.blocks[0].childCount, 3)
  assert.equal(e.cursor.parent, e.blocks[0].child(0).child(0))
  assert.equal(e.cursor.parentOffset, 2)
  assert.ok(undo(e.state, e.dispatch))
  assert.ok(e.state.doc.eq(original))
  assert.ok(redo(e.state, e.dispatch))
  assert.equal(e.blocks[0].childCount, 3)
})

test('block deletion prefers a list paragraph and keeps the mapped selection without a destination', () => {
  const list = n.bullet_list.create(null, item(p(txt('末尾')), n.horizontal_rule.create()))
  const e = editor(list, n.code_block.create(), p(txt('後')))
  e.select(n.code_block, 0)
  assert.ok(e.backspace())
  assert.equal(e.cursor.parent, e.blocks[0].child(0).child(0))
  assert.equal(e.cursor.parentOffset, 2)

  const empty = editor(p(txt('範囲')), n.bullet_list.create(), n.horizontal_rule.create())
  const from = empty.position(n.paragraph) + 1
  empty.range(from, from + 2)
  const range = empty.state.selection
  assert.ok(deleteBlock(empty.view, empty.position(n.horizontal_rule)))
  assert.ok(empty.state.selection.eq(range))
  assert.ok(undo(empty.state, empty.dispatch))
  assert.ok(empty.state.selection.eq(range))
})

test('Backspace outdents an empty item once per press through mixed list levels', () => {
  for (const outer of [n.bullet_list, n.ordered_list]) {
    const inner = outer === n.bullet_list ? n.ordered_list : n.bullet_list
    const deep = outer.create(null, [item(p(txt('直前'))), item(p())])
    const e = editor(outer.create(null, [
      item(p(txt('先頭'))),
      item(p(txt('親')), inner.create(null, item(p(txt('子')), deep))),
    ]))
    e.select(n.paragraph, 0, 4)
    const empty = e.cursor.parent
    const before = e.state
    const emptyItem = e.cursor.node(-1)
    const depths = [e.cursor.depth - 2, e.cursor.depth - 4]
    for (const depth of depths) {
      assert.ok(e.backspace())
      assert.equal(e.cursor.depth, depth)
      assert.equal(e.cursor.parent, empty)
      assert.equal(e.cursor.node(-1).attrs.key, emptyItem.attrs.key)
      assert.equal(e.cursor.parentOffset, 0)
    }
    const outerList = e.blocks[0]
    assert.deepEqual(outerList.children.map(node => node.textContent), ['先頭', '親子直前', ''])
    assert.equal(outerList.child(1).lastChild!.type, inner)
    assert.equal(outerList.child(1).lastChild!.firstChild!.lastChild!.type, outer)
    assert.ok(e.backspace())
    assert.deepEqual(e.blocks.map(node => node.type), [outer, n.paragraph])
    assert.equal(e.cursor.parent, empty)
    assert.equal(undoDepth(e.state), 3)
    const after = e.state.doc
    for (let i = 0; i < 3; i++) assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(before.doc))
    assert.ok(e.state.selection.eq(before.selection))
    for (let i = 0; i < 3; i++) assert.ok(redo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(after))
  }
})

test('Backspace lifts an empty item, then moves its children back beside their former siblings', () => {
  const e = editor(n.bullet_list.create(null, [
    item(p(txt('親')), n.ordered_list.create(null, [item(p(txt('前'))), item(p()), item(p(txt('後')))])),
    item(p(txt('外の次項目'))),
  ]))
  const original = e.blocks[0]
  const nested = original.child(0).child(1)
  e.select(n.paragraph, 0, 2)
  assert.ok(e.backspace())
  const list = e.blocks[0], lifted = list.child(1)
  assert.equal(list.child(0).attrs.key, original.child(0).attrs.key)
  assert.ok(list.child(2).eq(original.child(1)))
  assert.equal(lifted.attrs.key, nested.child(1).attrs.key)
  assert.equal(e.cursor.node(-1), lifted)
  assert.ok(e.cursor.parent.eq(nested.child(1).firstChild!))
  assert.deepEqual(list.child(0).child(1).children, [nested.child(0)])
  const following = lifted.child(1)
  assert.equal(following.type, n.ordered_list)
  assert.deepEqual(following.children, [nested.child(2)])
  const before = e.state
  assert.ok(e.backspace())
  const merged = e.blocks[0].child(0).child(1)
  assert.equal(e.blocks[0].childCount, 2)
  assert.ok(e.blocks[0].child(1).eq(original.child(1)))
  assert.equal(merged.attrs.key, nested.attrs.key)
  assert.deepEqual(merged.children.map(child => child.attrs.key), [nested.child(0).attrs.key, nested.child(2).attrs.key])
  assert.ok(e.cursor.parent.eq(nested.child(0).firstChild!))
  assert.equal(e.cursor.parentOffset, 1)
  assert.equal(undoDepth(e.state), 2)
  const after = e.state
  assert.ok(undo(e.state, e.dispatch))
  assert.ok(e.state.doc.eq(before.doc))
  assert.ok(e.state.selection.eq(before.selection))
  assert.ok(redo(e.state, e.dispatch))
  assert.ok(e.state.doc.eq(after.doc))
  assert.deepEqual(e.state.selection.toJSON(), after.selection.toJSON())
})

test('Backspace on an empty parent returns to the previous body, skipping code and tables and preserving list kinds', () => {
  const table = makeTable(null, 'none', null, [blankRow(1)])
  const e = editor(n.bullet_list.create(null, [
    item(p(txt('C')), n.ordered_list.create(null, [item(p(txt('D'), br())), item(n.code_block.create(), table)])),
    item(p(txt('E')), n.bullet_list.create(null, item(p(txt('F'))))),
  ]))
  e.select(n.paragraph, 1, 2)
  assert.equal(e.backspace(), false)
  e.dispatch(e.state.tr.delete(e.cursor.pos - 1, e.cursor.pos))
  const before = e.state
  assert.equal(e.cursor.parent.content.size, 0)
  assert.ok(e.beforeinput('deleteContentBackward'))
  assert.equal(e.blocks[0].childCount, 1)
  assert.deepEqual(e.blocks[0].child(0).children.map(node => node.type.name), ['paragraph', 'ordered_list', 'bullet_list'])
  assert.equal(e.cursor.parent.textContent, 'D\n')
  assert.equal(e.cursor.parentOffset, 2)
  assert.equal(undoDepth(e.state), 2)
  assert.ok(undo(e.state, e.dispatch))
  assert.ok(e.state.doc.eq(before.doc))
  assert.ok(e.state.selection.eq(before.selection))
})

test('Backspace on a leading empty parent promotes its children and targets the first body start', () => {
  for (const type of [n.ordered_list, n.bullet_list]) {
    const children = type.create(null, [item(n.code_block.create(null, txt('code'))), item(p(txt('F')))])
    const e = editor(p(txt('前')), n.ordered_list.create(null, [item(p(), children), item(p(txt('G')))]))
    e.select(n.paragraph, 0, 1)
    const before = e.state
    assert.ok(e.backspace())
    assert.equal(e.blocks[1].type, type)
    assert.equal(e.blocks.length, type === n.ordered_list ? 2 : 3)
    assert.equal(e.blocks[1].childCount, type === n.ordered_list ? 3 : 2)
    assert.equal(e.cursor.parent.textContent, 'F')
    assert.equal(e.cursor.parentOffset, 0)
    assert.equal(e.cursor.depth, before.selection.$from.depth)
    assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(before.doc))
    assert.ok(e.state.selection.eq(before.selection))
  }
})

test('Backspace handles a sole empty item and leaves actual inline content to ordinary deletion', () => {
  const e = editor(n.bullet_list.create(null, item(p())))
  e.select(n.paragraph, 0)
  assert.ok(e.backspace())
  assert.deepEqual(e.blocks.map(node => node.type), [n.paragraph])
  assert.ok(e.backspace())
  assert.equal(e.blocks.length, 0)
  assert.equal(e.cursor.parent.type, n.root_heading)
  assert.equal(e.cursor.parentOffset, e.cursor.parent.content.size)
  e.range(e.cursor.start(), e.cursor.end())
  e.dispatch(e.state.tr.deleteSelection())
  assert.equal(e.backspace(), false)
  assert.equal(e.cursor.parent.type, n.root_heading)

  for (const node of [txt('　'), br(), n.empty_inline.create()]) {
    const content = editor(n.bullet_list.create(null, item(p(node))))
    content.select(n.paragraph, 0)
    const state = content.state
    assert.ok(content.backspace())
    assert.equal(content.state, state)
    content.select(n.paragraph, 1)
    assert.equal(content.backspace(), node.type === n.empty_inline)
  }
})

test('both Enter keys insert a literal LF in a code block', () => {
  const e = editor(n.code_block.create(null, txt('a')))
  e.select(n.code_block, 1)
  assert.ok(e.key())
  assert.ok(e.key({ shiftKey: true }))
  assert.equal(e.cursor.nodeBefore!.text, 'a\n\n')
})

test('Alt+Enter replaces selected text in header and body cells with a marked break', () => {
  const strong = schema.marks.strong
  const row = () => n.table_row.create(null, n.table_cell.create(null, txt('abcd', [strong.create({ key: newKey(), depth: 0 })])))
  const e = editor(makeTable(null, 'first_row', n.caption.create(null, txt('題')), [row(), row()]))
  for (const cell of [n.table_header, n.table_cell]) {
    const start = e.position(cell) + 1
    e.range(start + 1, start + 3)
    const source = e.state
    assert.ok(e.key({ altKey: true }))
    assert.ok(e.beforeinput('insertLineBreak'))
    assert.equal(e.cursor.parent.type, cell)
    assert.equal(e.cursor.parent.textContent, 'a\nd')
    assert.equal(e.cursor.nodeBefore!.type, n.hard_break)
    assert.ok(strong.isInSet(e.cursor.nodeBefore!.marks))
    assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(source.doc))
    assert.ok(e.state.selection.eq(source.selection))
  }
  e.select(n.caption, 1)
  assert.equal(e.key(), false)
  assert.equal(e.key({ altKey: true }), false)
})

test('Enter and Shift+Enter traverse the logical column and stop at the table edges', () => {
  const cell = (label: string, attrs?: { rowspan?: number; colspan?: number }) =>
    n.table_cell.create(attrs, txt(label))
  const e = editor(makeTable(null, 'first_row', null, [
    n.table_row.create(null, [cell('見出し', { colspan: 2 }), cell('右')]),
    n.table_row.create(null, [cell('左', { rowspan: 2 }), cell('中', { colspan: 2 })]),
    n.table_row.create(null, cell('末尾', { colspan: 2 })),
  ]), p(txt('表の後')))
  const source = e.state.doc
  e.select(n.table_header, 1)
  const composing = e.state
  assert.ok(e.key({ isComposing: true }))
  assert.equal(e.beforeinput('insertParagraph'), false)
  assert.equal(e.state, composing)
  e.range(e.position(n.table_header) + 1, e.position(n.table_header) + 3)
  for (const [shiftKey, label] of [[false, '左'], [false, '左'], [true, '見出し']] as const) {
    assert.ok(e.key({ shiftKey }))
    assert.equal(e.cursor.parent.textContent, label)
    assert.equal(e.cursor.parentOffset, 0)
  }
  e.select(n.table_header, 1, 1)
  const first = e.state
  assert.ok(e.key({ shiftKey: true }))
  assert.equal(e.state, first)
  for (const [shiftKey, label] of [[false, '中'], [false, '末尾'], [true, '中'], [true, '見出し']] as const) {
    assert.ok(e.key({ shiftKey }))
    assert.equal(e.cursor.parent.textContent, label)
    assert.equal(e.cursor.parentOffset, 0)
  }
  assert.equal(e.state.doc, source)
  assert.equal(undoDepth(e.state), 0)
  e.select(n.table_cell, 1, 2)
  const last = e.state
  assert.ok(e.key())
  assert.equal(e.state, last)

  const cells = TableRangeSelection.between(source.resolve(e.position(n.table_cell) + 1), e.cursor)
  assert.ok(cells)
  e.dispatch(e.state.tr.setSelection(cells))
  const selected = e.state
  assert.ok(e.key())
  assert.ok(e.key({ shiftKey: true }))
  assert.ok(e.key({ altKey: true }))
  assert.equal(e.state, selected)
})

test('table Enter intents survive beforeinput and a synthetic keydown without running twice', () => {
  const table = makeTable(null, 'first_row', null, [blankRow(1), blankRow(1), blankRow(1)])
  for (const [options, target, text] of [
    [{}, n.table_cell, ''], [{ shiftKey: true }, n.table_header, ''], [{ altKey: true }, n.table_cell, '\n'],
  ] as const) {
    const e = editor(table)
    e.select(n.table_cell, 0)
    assert.equal(events.keydown!.call(editorInputPlugin, e.view, enterEvent(options)), false)
    assert.ok(e.beforeinput('insertParagraph'))
    const after = e.state
    assert.ok(props.handleKeyDown!.call(editorInputPlugin, e.view, enterEvent({ target: null })))
    assert.equal(e.state, after)
    assert.equal(e.cursor.parent.type, target)
    assert.equal(e.cursor.parent.textContent, text)
    if (!('shiftKey' in options) && !('altKey' in options)) assert.equal(e.cursor.index(-2), 1)
  }

  const e = editor(table)
  e.select(n.table_cell, 0)
  const original = e.state
  assert.ok(e.key({ altKey: true, isComposing: true }))
  assert.equal(e.beforeinput('insertLineBreak'), false)
  for (const modifier of [{ shiftKey: true }, { ctrlKey: true }, { getModifierState: (name: string) => name === 'AltGraph' }]) {
    assert.equal(e.key({ altKey: true, ...modifier }), false)
    assert.equal(e.beforeinput('insertLineBreak'), false)
  }
  assert.equal(e.state, original)
  assert.ok(e.beforeinput('insertLineBreak'))
  assert.equal(e.cursor.parent.textContent, '\n')
})

test('Markdown conversion is an isolated undo and redo step, with the literal source and caret restored', () => {
  for (const marker of ['#', '##', '###', '####', '#####', '######', '-', '*', '+', '1.']) {
    const e = editor(n.quote.create(null, p()))
    e.select(n.paragraph, 0)
    e.type(marker + ' ')
    e.type('文章')
    const source = e.state.doc, caret = e.state.selection, key = e.cursor.parent.attrs.key
    assert.ok(e.key())
    const block = e.blocks[0].child(0)
    assert.equal(e.cursor.parent.type, n.paragraph)
    assert.equal(e.cursor.parent.content.size, 0)
    if (marker.startsWith('#')) {
      assert.equal(block.type, n.section)
      assert.equal(block.attrs.anchor, key)
      assert.equal(block.child(0).attrs.level, marker.length)
      assert.equal(block.child(0).textContent, '文章')
      assert.equal(e.cursor.parent, block.child(1))
    } else {
      assert.equal(block.type, marker === '1.' ? n.ordered_list : n.bullet_list)
      assert.equal(block.child(0).child(0).attrs.key, key)
      assert.equal(block.child(0).textContent, '文章')
      assert.equal(e.cursor.parent, block.child(1).child(0))
    }
    const converted = e.state.doc, destination = e.state.selection
    e.type('続き')
    assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(converted))
    assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(source))
    assert.ok(e.state.selection.eq(caret))
    assert.ok(redo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(converted))
    assert.ok(e.state.selection.eq(destination))
  }
})

test('list conversion preserves styled payloads, and a heading shortcut protects unsupported inline semantics', () => {
  const strong = schema.marks.strong.create({ key: newKey(), depth: 0 })
  const e = editor(p(txt('- '), txt('強調', [strong]), txt('普通')))
  const source = e.blocks[0]
  e.select(n.paragraph, source.content.size)
  assert.ok(e.key())
  assert.ok(e.blocks[0].child(0).child(0).content.eq(source.content.cut(2)))
  for (const content of [p(txt('# '), txt('強調', [strong])), p(txt('# '), n.empty_inline.create(), txt('末'))]) {
    const guarded = editor(content)
    guarded.select(n.paragraph, content.content.size)
    assert.ok(guarded.key())
    assert.deepEqual(guarded.blocks.map(node => node.type), [n.paragraph, n.paragraph])
    assert.equal(guarded.blocks[0].textContent, content.textContent)
    assert.equal(guarded.cursor.parent, guarded.blocks[1])
  }
})

test('Markdown requires an explicit plain Enter at the end of a single logical paragraph with a payload', () => {
  for (const content of [p(txt('####### x')), p(txt('2. x')), p(txt(' # x')), p(txt('#　x')), p(txt('#  \t')), p(txt('# x'), br(), txt('y'))]) {
    const e = editor(content)
    e.select(n.paragraph, content.content.size)
    assert.ok(e.key())
    assert.equal(e.blocks[0].type, n.paragraph)
  }
  const e = editor(p())
  e.select(n.paragraph, 0)
  e.dispatch(e.state.tr.insertText('# test').setMeta('uiEvent', 'paste'))
  assert.equal(e.blocks[0].type, n.paragraph)
  e.select(n.paragraph, 3)
  assert.ok(e.key())
  assert.deepEqual(e.blocks.map(node => node.textContent), ['# t', 'est'])
  const literal = editor(p(txt('# test')))
  literal.select(n.paragraph, 6)
  assert.ok(literal.key({ shiftKey: true }))
  assert.deepEqual(literal.blocks.map(node => node.textContent), ['# test\n'])
  const list = editor(n.bullet_list.create(null, item(p(txt('# test')))))
  list.select(n.paragraph, 6)
  assert.ok(list.key())
  assert.deepEqual(list.blocks[0].children.map(i => i.textContent), ['# test', ''])
})

test('IME confirmation, modified keys and ranges across different block structures preserve the document', () => {
  const e = editor(p(txt('# 原文')), n.quote.create(null, p(txt('引用'))), p(txt('末')))
  e.select(n.paragraph, 4)
  const source = e.state.doc
  e.key({ isComposing: true })
  assert.equal(e.beforeinput('insertParagraph'), false)
  e.key({ keyCode: 229 })
  assert.equal(e.beforeinput('insertParagraph'), false)
  events.keyup!.call(editorInputPlugin, e.view, {} as KeyboardEvent)
  events.compositionend!.call(editorInputPlugin, e.view, {} as CompositionEvent)
  assert.equal(e.beforeinput('insertText'), false)
  assert.ok(e.key())
  assert.equal(e.beforeinput('insertParagraph'), false)
  events.keyup!.call(editorInputPlugin, e.view, {} as KeyboardEvent)
  assert.equal(e.beforeinput('insertParagraph', { isComposing: true }), false)
  for (const options of [{ ctrlKey: true }, { altKey: true }, { metaKey: true }, { key: 'F10', shiftKey: true }]) assert.equal(e.key(options), false)
  e.range(e.position(n.paragraph) + 1, e.position(n.paragraph, 2) + 2)
  assert.ok(e.key())
  assert.ok(!e.state.selection.empty)
  assert.equal(e.state.doc, source)
})

test('Enter from a selected block opens an adjacent paragraph and Undo restores the selection', () => {
  const e = editor(n.quote.create(null, p(txt('引用'))), p(txt('末')))
  const source = e.state.doc
  const selected = NodeSelection.create(source, e.position(n.quote))
  e.dispatch(e.state.tr.setSelection(selected))
  assert.ok(e.key({ shiftKey: true }))
  assert.equal(e.state.doc, source)
  assert.ok(e.state.selection.eq(selected))
  assert.ok(e.key())
  assert.deepEqual(e.blocks.map(node => node.textContent), ['引用', '', '末'])
  assert.equal(e.cursor.parent, e.blocks[1])
  assert.ok(undo(e.state, e.dispatch))
  assert.ok(e.state.doc.eq(source))
  assert.ok(e.state.selection.eq(selected))
})

test('keyboard and mobile beforeinput dispatch each kind of Enter once in either order', () => {
  for (const shiftKey of [false, true]) {
    const inputType = shiftKey ? 'insertLineBreak' : 'insertParagraph'
    const expected = shiftKey ? ['a\n'] : ['a', '']
    const keyboard = editor(p(txt('a')))
    keyboard.select(n.paragraph, 1)
    assert.ok(keyboard.key({ shiftKey }))
    assert.ok(keyboard.beforeinput(inputType))
    assert.deepEqual(keyboard.blocks.map(node => node.textContent), expected)

    const mobile = editor(p(txt('a')))
    mobile.select(n.paragraph, 1)
    assert.ok(mobile.beforeinput(inputType))
    // ProseMirror's iOS fallback creates a key event with no DOM target.
    assert.ok(props.handleKeyDown!.call(editorInputPlugin, mobile.view, { key: 'Enter', target: null } as KeyboardEvent))
    assert.deepEqual(mobile.blocks.map(node => node.textContent), expected)
    assert.equal(mobile.beforeinput('insertFromPaste'), false)
  }
})

test('keyboard and mobile beforeinput outdent an empty item once per input', () => {
  for (const useKeyDown of [true, false]) {
    const nested = n.bullet_list.create(null, item(p()))
    const e = editor(n.ordered_list.create(null, item(p(txt('親')), nested)))
    e.select(n.paragraph, 0, 1)
    const original = e.state
    assert.equal(e.backspace({ ctrlKey: true }), false)
    assert.equal(e.beforeinput('deleteContentBackward'), false)
    assert.ok(e.backspace({ isComposing: true }))
    assert.equal(e.beforeinput('deleteContentBackward'), false)
    assert.equal(e.state, original)
    if (useKeyDown) {
      assert.ok(e.backspace())
      assert.ok(e.beforeinput('deleteContentBackward'))
    } else {
      assert.ok(e.beforeinput('deleteContentBackward'))
      const replay = { key: 'Backspace', target: null } as KeyboardEvent
      assert.ok(props.handleKeyDown!.call(editorInputPlugin, e.view, replay))
    }
    assert.deepEqual(e.blocks.map(node => node.type), [n.ordered_list])
    assert.deepEqual(e.blocks[0].children.map(node => node.textContent), ['親', ''])
    assert.equal(e.cursor.parent, e.blocks[0].child(1).firstChild)
    assert.ok(e.backspace())
    assert.deepEqual(e.blocks.map(node => node.type), [n.ordered_list, n.paragraph])
    assert.equal(e.cursor.parent, e.blocks[1])
  }
})

test('only gaps at disabled block ends are redirected, without adding history', () => {
  const nested = n.ordered_list.create(null, item(p()))
  const list = n.bullet_list.create(null, [item(p(txt('外')), nested), item(n.code_block.create())])
  const e = editor(p(txt('前'), br(), n.empty_inline.create()), list, p(txt('後')))
  const doc = e.state.doc
  e.gap(e.position(n.bullet_list))
  assert.equal(e.cursor.parent, e.blocks[0])
  assert.equal(e.cursor.parentOffset, 3)
  e.gap(e.position(n.paragraph, 3))
  assert.equal(e.cursor.pos, e.position(n.paragraph, 2) + 1)
  e.gap(e.position(n.paragraph))
  assert.ok(e.state.selection instanceof GapCursor)
  assert.equal(e.state.doc, doc)
  assert.equal(undoDepth(e.state), 0)
  assert.equal(redoDepth(e.state), 0)
})

test('Undo repairs an old list-end gap and leaves the edit available to Redo', () => {
  const { doc } = editor(n.ordered_list.create(null, item(p(txt('本文')), n.horizontal_rule.create()))).state
  const selection = new GapCursor(doc.resolve(doc.content.size - 1))
  let state = EditorState.create({ doc, selection, plugins: [history(), blockCursorPlugin] })
  const dispatch = (tr: Transaction) => { state = state.apply(tr) }
  dispatch(state.tr.insertText('続き'))
  const edited = state.doc
  assert.ok(undo(state, dispatch))
  assert.ok(state.doc.eq(doc))
  assert.ok(state.selection instanceof TextSelection)
  assert.equal(state.selection.$head.parent.textContent, '本文')
  assert.equal(state.selection.$head.parentOffset, 2)
  assert.equal(undoDepth(state), 0)
  assert.equal(redoDepth(state), 1)
  assert.ok(redo(state, dispatch))
  assert.ok(state.doc.eq(edited))
  assert.equal(undoDepth(state), 1)
})

test('gaps after empty lists use an adjacent paragraph or restore the prior range across edits', () => {
  const e = editor(n.bullet_list.create(), p(txt('本文')), n.ordered_list.create(null, item()))
  e.gap(e.position(n.paragraph))
  assert.equal(e.cursor.parent, e.blocks[1])
  assert.equal(e.cursor.parentOffset, 0)
  e.range(e.cursor.pos + 2, e.cursor.pos)
  const range = e.state.selection
  const end = e.position(n.ordered_list) + e.blocks[2].nodeSize
  e.gap(end)
  assert.ok(e.state.selection.eq(range))
  const tr = e.state.tr.insert(e.position(n.bullet_list), p(txt('追加')))
  const mapped = tr.selection
  e.dispatch(tr.setSelection(new GapCursor(tr.doc.resolve(tr.mapping.map(end)))))
  assert.ok(e.state.selection.eq(mapped))
  assert.equal(e.cursor.parent, e.blocks[2])
  assert.equal(undoDepth(e.state), 1)
})

test('restoring a previous gap respects a paragraph newly inserted at its position', () => {
  const e = editor(n.bullet_list.create())
  const start = e.position(n.bullet_list)
  e.gap(start)
  const tr = e.state.tr.insert(start, p(txt('追加')))
  e.dispatch(tr.setSelection(new GapCursor(tr.doc.resolve(tr.doc.content.size - 1))))
  assert.equal(e.cursor.parent, e.blocks[0])
  assert.equal(e.cursor.parentOffset, 2)
})

test('inserting lists without paragraphs at a gap keeps the gap before them', () => {
  const list = n.ordered_list.create(null, item(n.code_block.create(null, txt('code'))))
  for (const inserted of [list, [list, n.bullet_list.create()]]) {
    const e = editor(n.horizontal_rule.create())
    const pos = e.position(n.horizontal_rule) + 1
    e.gap(pos)
    e.dispatch(e.state.tr.insert(pos, inserted))
    assert.ok(e.state.selection instanceof GapCursor)
    assert.equal(e.cursor.pos, pos)
    assert.equal(e.cursor.nodeAfter, e.blocks[1])
    assert.equal(undoDepth(e.state), 1)
  }
})

const forward = { key: 'Delete', keyCode: 46 }

test('Backspace and Delete join only the touching paragraphs of sibling list items in one edit', () => {
  const strong = schema.marks.strong.create({ key: newKey(), depth: 0 })
  for (const type of [n.bullet_list, n.ordered_list]) {
    for (const backwards of [false, true]) {
      const child = n.bullet_list.create(null, item(p(txt('子'))))
      const list = type.create(null, [
        item(p(txt('前')), p(txt('左'), br())), item(p(txt('右', [strong])), child), item(p(txt('後'))),
      ])
      const e = editor(n.ordered_list.create(null, item(p(txt('親')), list)))
      e.select(n.paragraph, backwards ? 0 : 2, backwards ? 3 : 2)
      const before = e.state
      const original = e.cursor.node(-2)
      assert.ok(backwards ? e.backspace() : e.key(forward))
      assert.ok(e.beforeinput(backwards ? 'deleteContentBackward' : 'deleteContentForward'))
      const joined = e.cursor.node(-2)
      assert.equal(joined.childCount, 2)
      assert.equal(joined.child(0).attrs.key, original.child(0).attrs.key)
      assert.ok(joined.child(0).child(0).eq(original.child(0).child(0)))
      assert.ok(joined.child(0).child(2).eq(original.child(1).child(1)))
      assert.ok(joined.child(1).eq(original.child(2)))
      assert.equal(e.cursor.parent.attrs.key, original.child(0).child(1).attrs.key)
      assert.equal(e.cursor.parent.textContent, '左\n右')
      assert.ok(strong.isInSet(e.cursor.nodeAfter!.marks))
      assert.equal(e.cursor.parentOffset, 2)
      const after = e.state.doc
      e.type('!')
      assert.equal(undoDepth(e.state), 2)
      assert.ok(undo(e.state, e.dispatch))
      assert.ok(e.state.doc.eq(after))
      assert.ok(undo(e.state, e.dispatch))
      assert.ok(e.state.doc.eq(before.doc))
      assert.ok(e.state.selection.eq(before.selection))
    }
  }
})

test('Backspace and Delete only move the caret across list levels and kinds', () => {
  for (const type of [n.bullet_list, n.ordered_list]) {
    const other = type === n.bullet_list ? n.ordered_list : n.bullet_list
    const e = editor(
      type.create(null, [
        item(p(txt('C')), type.create(null, item(p(txt('D')))), other.create(null, item(p(txt('E'))))),
        item(p(txt('F'))),
      ]),
      other.create(null, item(p(txt('G')))),
    )
    const original = e.state.doc
    for (let i = 0; i < 4; i++) {
      e.select(n.paragraph, 1, i)
      const left = e.state.selection
      assert.ok(e.key(forward))
      assert.equal(e.cursor.pos, e.position(n.paragraph, i + 1) + 1)
      assert.equal(e.state.doc, original)
      assert.ok(e.beforeinput('deleteContentBackward'))
      assert.ok(e.state.selection.eq(left))
      assert.equal(e.state.doc, original)
      assert.equal(undoDepth(e.state), 0)
    }
  }
})

test('list edges consume deletion without lifting or crossing a heading, quote edge or bodyless item', () => {
  for (const quoted of [true, false]) {
    const list = n.bullet_list.create(null, [item(p(txt('A'))), item(n.code_block.create()), item(p(txt('B')))])
    const e = editor(quoted ? n.quote.create(null, list) : list)
    for (const i of [0, 1]) {
      e.select(n.paragraph, 0, i)
      const start = e.state
      assert.ok(e.backspace())
      assert.equal(e.state, start)
      e.select(n.paragraph, 1, i)
      const end = e.state
      assert.ok(e.key(forward))
      assert.equal(e.state, end)
    }
  }
})

test('deletion at the edges of a list moves into adjacent body text without changing the list', () => {
  const e = editor(p(txt('前')), n.ordered_list.create(null, item(p(txt('中')))), p(txt('後')))
  const doc = e.state.doc
  e.select(n.paragraph, 0, 1)
  assert.ok(e.backspace())
  assert.equal(e.cursor.pos, e.position(n.paragraph) + 2)
  e.select(n.paragraph, 1, 1)
  assert.ok(e.beforeinput('deleteContentForward'))
  assert.equal(e.cursor.pos, e.position(n.paragraph, 2) + 1)
  assert.equal(e.state.doc, doc)
  assert.equal(undoDepth(e.state), 0)
})

test('Delete before a list enters its first body paragraph exactly once for keyboard and beforeinput', () => {
  const table = makeTable(null, 'none', n.caption.create(null, txt('題')), [blankRow(1)])
  const nested = n.bullet_list.create(null, item(p(n.empty_inline.create(), txt('先頭'))))
  for (const keyboard of [true, false]) {
    const e = editor(n.horizontal_rule.create(), n.ordered_list.create(null, [
      item(n.code_block.create(), table), item(nested), item(p(txt('末尾'))),
    ]))
    e.gap(e.position(n.ordered_list))
    const original = e.state.doc
    if (keyboard) {
      assert.ok(e.key(forward))
      assert.ok(e.beforeinput('deleteContentForward'))
    } else {
      assert.ok(e.beforeinput('deleteContentForward'))
      const replay = { key: 'Delete', target: null } as KeyboardEvent
      assert.ok(props.handleKeyDown!.call(editorInputPlugin, e.view, replay))
    }
    assert.equal(e.cursor.pos, e.position(n.paragraph) + 1)
    assert.equal(e.state.doc, original)
    assert.equal(undoDepth(e.state), 0)
    // Only a fresh Delete removes the atom. Ordinary text is left to the browser.
    assert.ok(e.key(forward))
    assert.equal(e.cursor.nodeAfter!.text, '先頭')
    assert.equal(e.key(forward), false)
    assert.equal(e.beforeinput('deleteContentForward'), false)
    assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(original))
  }
})

test('a list with no body paragraph consumes Delete without crossing into the next block', () => {
  for (const list of [n.bullet_list.create(), n.ordered_list.create(null, item(n.code_block.create()))]) {
    const e = editor(list, p(txt('後')))
    e.gap(e.position(list.type))
    const original = e.state
    assert.ok(e.beforeinput('deleteContentForward'))
    assert.ok(e.key(forward))
    assert.equal(e.state, original)
  }
})

test('Delete leaves composition, modified keys, other gaps and explicit list selections alone', () => {
  const e = editor(n.code_block.create(), n.bullet_list.create(null, item(p(txt('項目')))), p(txt('後')))
  e.gap(e.position(n.code_block))
  assert.equal(e.key(forward), false)
  e.gap(e.position(n.bullet_list))
  const original = e.state
  assert.ok(e.key({ ...forward, isComposing: true }))
  assert.equal(e.beforeinput('deleteContentForward'), false)
  assert.equal(e.beforeinput('deleteContentForward', { isComposing: true }), false)
  for (const modifier of [{ ctrlKey: true }, { shiftKey: true }]) {
    assert.equal(e.key({ ...forward, ...modifier }), false)
    assert.equal(e.beforeinput('deleteContentForward'), false)
  }
  assert.equal(e.state, original)
  e.dispatch(e.state.tr.setSelection(NodeSelection.create(e.state.doc, e.position(n.bullet_list))))
  assert.equal(e.key(forward), false)
  assert.ok(e.state.selection instanceof NodeSelection)
  e.range(e.position(n.paragraph) + 1, e.position(n.paragraph, 1) + 2)
  const range = e.state
  assert.equal(e.beforeinput('deleteContentForward'), false)
  assert.equal(e.state, range)
})

test('Redo of a rule inserted before a list restores the gap and Delete can enter an empty paragraph', () => {
  const e = editor(p(), n.bullet_list.create(null, item(p())))
  e.select(n.paragraph, 0)
  assert.ok(insertRule(e.state, e.dispatch))
  assert.ok(e.state.selection instanceof GapCursor)
  assert.ok(undo(e.state, e.dispatch))
  assert.ok(redo(e.state, e.dispatch))
  assert.ok(e.state.selection instanceof GapCursor)
  assert.equal(e.cursor.pos, e.position(n.bullet_list))
  assert.ok(e.key(forward))
  assert.equal(e.cursor.pos, e.position(n.paragraph) + 1)
  assert.equal(undoDepth(e.state), 1)
})

test('standalone rule preserves the paragraph key, exits the block and undoes as a single edit', () => {
  const e = editor(p(txt('前')), p(txt('---')), p(txt('後')))
  e.select(n.paragraph, 3, 1)
  const original = e.state.doc
  assert.ok(e.key())
  assert.equal(e.blocks[1].type, n.horizontal_rule)
  assert.equal(e.blocks[1].attrs.key, original.firstChild!.child(2).attrs.key)
  assert.equal(e.cursor.parent, e.blocks[2])
  assert.equal(e.cursor.parentOffset, 0)
  assert.ok(undo(e.state, e.dispatch))
  assert.ok(e.state.doc.eq(original))
  assert.ok(redo(e.state, e.dispatch))
  assert.equal(e.blocks[1].type, n.horizontal_rule)
  const end = editor(p(txt('---')))
  end.select(n.paragraph, 3)
  assert.ok(end.beforeinput('insertParagraph'))
  assert.equal(end.blocks.length, 1)
  assert.equal(end.state.selection.toJSON().type, 'gapcursor')
  assert.ok(undo(end.state, end.dispatch))
  assert.ok(redo(end.state, end.dispatch))
  assert.equal(end.state.selection.toJSON().type, 'gapcursor')
  end.type('続き')
  assert.deepEqual(end.blocks.map(b => b.type.name), ['horizontal_rule', 'paragraph'])
  assert.equal(end.blocks[1].textContent, '続き')
})

test('rule shortcut protects styled text, code, cells, normal text and manual line breaks', () => {
  for (const [paragraph, offset, shiftKey] of [
    [p(txt('---', [schema.marks.code.create()])), 3, false],
    [p(txt('---', [schema.marks.strong.create()])), 3, false],
    [p(txt('---')), 2, false], [p(txt('---')), 3, true],
    [p(txt(' ---')), 4, false], [p(txt('----')), 4, false],
  ] as const) {
    const e = editor(paragraph)
    e.select(n.paragraph, offset)
    assert.ok(e.key({ shiftKey }))
    assert.ok(e.blocks.every(block => block.type === n.paragraph))
    assert.match(e.root.textContent, /---/)
  }
  for (const type of [n.code_block, n.table_cell]) {
    const block = type === n.code_block ? type.create(null, txt('---'))
      : makeTable(null, 'none', null, [n.table_row.create(null, type.create(null, txt('---')))])
    const e = editor(block)
    e.select(type, 3)
    assert.ok(e.key())
    assert.match(e.blocks[0].textContent, /---/)
  }
})

test('Backspace removes only an empty code block or the selected block, preserving history and H1', () => {
  const table = makeTable(null, 'none', null, [blankRow(2)])
  for (const block of [table, n.code_block.create(), n.horizontal_rule.create()]) {
    const e = editor(block)
    const original = e.state.doc
    if (block.type === n.table) {
      e.select(n.table_cell, 0)
      assert.equal(e.backspace(), true)
      assert.ok(e.state.doc.eq(original))
    }
    if (block.type === n.code_block) e.select(block.type, 0)
    else e.dispatch(e.state.tr.setSelection(NodeSelection.create(original, e.position(block.type))))
    assert.ok(e.backspace())
    assert.equal(e.blocks.length, 0)
    assert.equal(e.root.firstChild!.textContent, 'Root')
    assert.equal(e.state.selection.toJSON().type, 'gapcursor')
    assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(original))
    assert.ok(redo(e.state, e.dispatch))
    assert.equal(e.blocks.length, 0)
  }
})

test('Ctrl or Meta Enter inserts a paragraph after the table once and preserves the cell and history', () => {
  const strong = schema.marks.strong.create({ key: newKey(), depth: 0 })
  for (const modifier of [{ ctrlKey: true }, { metaKey: true }]) {
    const e = editor(makeTable(null, 'none', null, [
      n.table_row.create(null, n.table_cell.create(null, txt('abcd', [strong]))),
    ]), p(txt('後')))
    e.select(n.table_cell, 2)
    const original = e.state
    assert.ok(e.key({ ...modifier, isComposing: true }))
    assert.equal(e.beforeinput('insertParagraph'), false)
    assert.equal(e.state, original)
    assert.ok(e.key(modifier))
    assert.ok(e.beforeinput('insertParagraph'))
    assert.ok(props.handleKeyDown!.call(editorInputPlugin, e.view, enterEvent({ target: null })))
    assert.ok(e.blocks[0].eq(original.doc.firstChild!.child(1)))
    assert.deepEqual(e.blocks.map(block => block.type), [n.table, n.paragraph, n.paragraph])
    assert.equal(e.cursor.parent, e.blocks[1])
    assert.equal(e.cursor.parentOffset, 0)
    assert.equal(undoDepth(e.state), 1)
    assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(original.doc))
    assert.ok(e.state.selection.eq(original.selection))
  }
})

test('cell delete keys act on inline atoms without crossing either cell boundary', () => {
  for (const backwards of [true, false]) {
    const image = n.inline_image.create({ image_key: 'asset' })
    const e = editor(makeTable(null, 'none', null, [
      n.table_row.create(null, [n.table_cell.create(null, [txt('a'), image, txt('b')]), n.table_cell.create()]),
    ]))
    const original = e.state.doc
    e.select(n.table_cell, backwards ? 2 : 1)
    const key = backwards ? { key: 'Backspace' } : forward
    assert.ok(e.key(key))
    assert.ok(e.state.selection instanceof NodeSelection && e.state.selection.node.type === n.inline_image)
    assert.equal(e.state.doc, original)
    assert.ok(e.key(key))
    assert.equal(e.cursor.parent.textContent, 'ab')
    assert.equal(e.cursor.parentOffset, 1)
    assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(original))
    assert.ok(e.state.selection instanceof NodeSelection)
    e.select(n.table_cell, backwards ? 0 : 3)
    const atEdge = e.state
    assert.ok(e.key(key))
    assert.equal(e.state, atEdge)
    e.select(n.table_cell, 0, 1)
    assert.ok(e.key(key))
    assert.ok(e.state.doc.eq(original))
  }
})

test('horizontal cell arrows visit inline images and their surrounding carets before crossing cells', () => {
  const image = n.inline_image.create({ image_key: 'asset' })
  const e = editor(makeTable(null, 'none', null, [
    n.table_row.create(null, [
      n.table_cell.create(null, [txt('a'), image, txt('b')]),
      n.table_cell.create(null, image),
    ]),
  ]), p(txt('outside')))
  Object.assign(e.view, { endOfTextblock: () => true })
  e.select(n.table_cell, 1)
  const original = e.state.doc
  assert.ok(e.key({ key: 'ArrowRight' }))
  assert.ok(e.state.selection instanceof NodeSelection && e.state.selection.node.type === n.inline_image)
  assert.ok(e.key({ key: 'ArrowRight' }))
  assert.equal(e.cursor.parentOffset, 2)
  e.select(n.table_cell, 3)
  assert.ok(e.key({ key: 'ArrowRight' }))
  assert.ok(e.state.selection instanceof NodeSelection && e.state.selection.node.type === n.inline_image)
  assert.equal(e.cursor.parentOffset, 0)
  assert.ok(e.key({ key: 'ArrowRight' }))
  assert.equal(e.cursor.parentOffset, 1)
  assert.ok(e.key({ key: 'ArrowRight' }))
  assert.equal(e.cursor.parent.textContent, 'outside')
  e.select(n.table_cell, 0, 1)
  assert.ok(e.key({ key: 'ArrowLeft' }))
  assert.equal(e.cursor.parentOffset, 3)
  e.select(n.table_cell, 2)
  assert.ok(e.key({ key: 'ArrowLeft' }))
  assert.ok(e.state.selection instanceof NodeSelection)
  assert.ok(e.key({ key: 'ArrowLeft' }))
  assert.equal(e.cursor.parentOffset, 1)
  assert.equal(e.state.doc, original)
  assert.equal(undoDepth(e.state), 0)
})

test('Enter moves from an image-only cell to an empty cell, and Mod-Enter inserts after the table', () => {
  const e = editor(makeTable(null, 'none', null, [
    n.table_row.create(null, n.table_cell.create(null, n.inline_image.create({ image_key: 'asset' }))),
    n.table_row.create(null, n.table_cell.create()),
  ]))
  e.select(n.table_cell, 0, 1)
  const original = e.state.doc
  assert.ok(e.key({ shiftKey: true }))
  assert.ok(e.state.selection instanceof NodeSelection && e.state.selection.node.type === n.inline_image)
  assert.ok(e.key())
  assert.equal(e.cursor.parent.content.size, 0)
  assert.equal(e.state.doc, original)
  assert.ok(e.key({ shiftKey: true }))
  assert.ok(e.key({ metaKey: true }))
  assert.equal(e.cursor.parent.type, n.paragraph)
  assert.equal(e.blocks[1], e.cursor.parent)
  assert.ok(e.blocks[0].eq(original.firstChild!.child(1)))
  assert.ok(undo(e.state, e.dispatch))
  assert.ok(e.state.doc.eq(original))
  assert.ok(e.state.selection instanceof NodeSelection)

  assert.ok(e.key({ altKey: true }))
  assert.deepEqual(e.cursor.parent.children.map(node => node.type), [n.inline_image, n.hard_break])
  assert.equal(e.cursor.parentOffset, 2)
  assert.ok(undo(e.state, e.dispatch))
  assert.ok(e.state.doc.eq(original))
  assert.ok(e.state.selection instanceof NodeSelection)
})

test('a selected inline image in a cell or paragraph is removed by one keyboard or beforeinput deletion', () => {
  for (const cell of [true, false]) {
    for (const backwards of [true, false]) {
      const image = n.inline_image.create({ image_key: 'asset' })
      const e = editor(cell ? makeTable(null, 'none', null, [n.table_row.create(null, n.table_cell.create(null, image))]) : p(image))
      const original = e.state.doc
      const pos = e.position(n.inline_image)
      e.dispatch(e.state.tr.setSelection(NodeSelection.create(original, pos)))
      assert.ok(e.beforeinput(backwards ? 'deleteContentBackward' : 'deleteContentForward'))
      assert.equal(e.cursor.parent.type, cell ? n.table_cell : n.paragraph)
      assert.equal(e.cursor.parent.content.size, 0)
      assert.ok(e.state.selection instanceof TextSelection)
      assert.equal(e.cursor.pos, pos)
      assert.equal(undoDepth(e.state), 1)
      assert.ok(undo(e.state, e.dispatch))
      assert.equal(e.state.selection.from, pos)
      assert.ok(e.state.selection instanceof NodeSelection)
      assert.ok(e.state.doc.eq(original))
      assert.ok(redo(e.state, e.dispatch))
      assert.equal(e.cursor.parent.content.size, 0)
      assert.ok(e.state.selection instanceof TextSelection)
      e.type('字')
      assert.equal(e.cursor.parent.textContent, '字')
    }
  }
})

test('a mouse press on an inline image or reference leaves atom selection in charge', () => {
  const plugin = createTablePointerPlugin()
  const e = editor(makeTable(null, 'none', null, [
    n.table_row.create(null, n.table_cell.create(null, n.inline_image.create({ image_key: 'asset' }))),
  ]))
  e.select(n.table_cell, 0)
  const original = e.state
  for (const hit of ['span.editor-inline-image', '.editor-reference', '[data-ssdf-reference]']) {
    const event = {
      defaultPrevented: false, button: 0, isPrimary: true, pointerType: 'mouse',
      target: { closest(selector: string) { return selector.split(', ').includes(hit) ? {} : null } },
      preventDefault() { assert.fail('The atom click must reach ProseMirror') },
    } as unknown as PointerEvent
    // The stub view has no coordinate APIs. A table gesture must never start.
    assert.equal(plugin.props.handleDOMEvents!.pointerdown!.call(plugin, e.view, event), false)
    assert.equal(e.state, original)
  }
})

test('vertical cell arrows retain native motion within multiline cells and visit empty neighbouring cells', () => {
  const e = editor(makeTable(null, 'none', null, [
    n.table_row.create(null, n.table_cell.create(null, [txt('a'), br(), txt('b')])),
    blankRow(1),
  ]))
  Object.assign(e.view, { endOfTextblock: () => false, nodeDOM: () => null })
  e.select(n.table_cell, 1)
  const before = e.state
  assert.equal(e.key({ key: 'ArrowDown' }), false)
  assert.equal(e.state, before)
  Object.assign(e.view, { endOfTextblock: () => true })
  e.select(n.table_cell, 3)
  assert.ok(e.key({ key: 'ArrowDown' }))
  assert.equal(e.cursor.parent.content.size, 0)
  assert.equal(e.cursor.parentOffset, 0)
  assert.ok(e.key({ key: 'ArrowUp' }))
  assert.equal(e.cursor.parent.textContent, 'a\nb')
  assert.equal(e.cursor.parentOffset, 3)
  assert.equal(e.state.doc, before.doc)
})
