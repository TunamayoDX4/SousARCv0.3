import assert from 'node:assert/strict'
import { test } from 'node:test'
import { history, redo, undo } from 'prosemirror-history'
import type { Mark, Node as PMNode, NodeType } from 'prosemirror-model'
import { EditorState, NodeSelection, TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { blockCursorPlugin } from '../src/editor/blockCursor.ts'
import { editorInputPlugin } from '../src/editor/editorInput.ts'
import { identityPlugin } from '../src/editor/identity.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { blankRow, makeTable } from '../src/editor/tableModel.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'

const n = schema.nodes
const props = editorInputPlugin.props
const events = props.handleDOMEvents!
const txt = (s: string, marks?: readonly Mark[]) => schema.text(s, marks)
const br = () => n.hard_break.create()
const p = (...nodes: PMNode[]) => n.paragraph.create(null, nodes)
const item = (...blocks: PMNode[]) => n.list_item.create(null, blocks)

function editor(...children: PMNode[]) {
  const doc = n.doc.create(null, n.root_section.create(null, [n.root_heading.create(null, txt('Root')), ...children]))
  let state = EditorState.create({ doc, plugins: [identityPlugin, history(), blockCursorPlugin, editorInputPlugin] })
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
    const event = { key: 'Enter', keyCode: 13, shiftKey: false, ...options } as KeyboardEvent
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

test('Shift+Enter keeps the list item and Enter advances or exits the list', () => {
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
  assert.deepEqual(e.blocks.map(node => node.type), [n.ordered_list, n.paragraph])
  assert.equal(e.blocks[0].childCount, 1)
  assert.equal(e.cursor.parent.content.size, 0)
})

test('list splits carry trailing blocks and outdent one nested level', () => {
  const e = editor(n.bullet_list.create(null, item(p(txt('a'), br(), br(), txt('b')), p(txt('c')))))
  e.select(n.paragraph, 2)
  assert.ok(e.key())
  assert.deepEqual(e.blocks[0].children.map(i => i.children.map(p => p.textContent)), [['a\n'], ['\nb', 'c']])
  e.select(n.paragraph, 0, 1)
  assert.ok(e.key())
  assert.deepEqual(e.blocks[0].children.map(i => i.children.map(p => p.textContent)), [['a\n'], [''], ['\nb', 'c']])
  const nested = editor(n.bullet_list.create(null, item(p(txt('外')), n.ordered_list.create(null, item(p())))))
  nested.select(n.paragraph, 0, 1)
  assert.ok(nested.key())
  assert.equal(nested.blocks[0].childCount, 2)
  assert.equal(nested.cursor.node(-1), nested.blocks[0].child(1))
})

test('an empty SSDF leaf survives exiting an otherwise blank list item', () => {
  const empty = n.empty_inline.create(null, null, [schema.marks.text_key.create({ key: newKey() })])
  const e = editor(n.bullet_list.create(null, [item(p(txt('上'))), item(p(br(), empty, txt('　'))), item(p(txt('下')))]))
  e.select(n.paragraph, 2, 1)
  assert.ok(e.key())
  assert.deepEqual(e.blocks.map(node => node.type), [n.bullet_list, n.paragraph, n.bullet_list])
  assert.deepEqual(e.blocks.map(node => node.textContent), ['上', '', '下'])
  assert.ok(e.blocks[1].child(0).eq(empty))
  assert.equal(e.cursor.parent, e.blocks[1])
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

test('Backspace in an empty bullet or numbered item leaves a paragraph and then rejoins the list', () => {
  for (const type of [n.bullet_list, n.ordered_list]) {
    const e = editor(type.create(null, [item(p(txt('前'))), item(p()), item(p(txt('後')))]))
    const original = e.blocks[0]
    const blank = original.child(1).child(0)
    e.select(n.paragraph, 0, 1)
    assert.ok(e.backspace())
    assert.deepEqual(e.blocks.map(node => node.type), [type, n.paragraph, type])
    assert.ok(e.cursor.parent.eq(blank))
    assert.equal(e.cursor.parentOffset, 0)

    assert.ok(e.backspace())
    assert.equal(e.blocks.length, 1)
    const joined = e.blocks[0]
    assert.equal(joined.attrs.key, original.attrs.key)
    assert.equal(joined.childCount, 2)
    assert.ok(joined.child(0).eq(original.child(0)))
    assert.ok(joined.child(1).eq(original.child(2)))
    assert.equal(e.cursor.parent, joined.child(0).child(0))
    assert.equal(e.cursor.parentOffset, 1)
  }
})

test('Backspace lifts an empty nested item to a regular paragraph inside its parent item', () => {
  const e = editor(n.bullet_list.create(null, [
    item(p(txt('親')), n.ordered_list.create(null, [item(p(txt('前'))), item(p()), item(p(txt('後')))])),
    item(p(txt('外の次項目'))),
  ]))
  const original = e.blocks[0].child(0)
  e.select(n.paragraph, 0, 2)
  assert.ok(e.backspace())
  assert.equal(e.cursor.node(-1).attrs.key, original.attrs.key)
  assert.deepEqual(e.cursor.node(-1).children.map(node => node.type), [n.paragraph, n.ordered_list, n.paragraph, n.ordered_list])
  assert.equal(e.cursor.parent.content.size, 0)
  assert.ok(e.backspace())
  assert.deepEqual(e.blocks[0].child(0).children.map(node => node.type), [n.paragraph, n.ordered_list])
  assert.deepEqual(e.blocks[0].child(0).child(1).children.map(node => node.textContent), ['前', '後'])
  assert.equal(e.cursor.parent.textContent, '前')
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
    assert.equal(content.backspace(), false)
    assert.equal(content.state, state)
  }
})

test('both Enter keys insert a literal LF in a code block', () => {
  const e = editor(n.code_block.create(null, txt('a')))
  e.select(n.code_block, 1)
  assert.ok(e.key())
  assert.ok(e.key({ shiftKey: true }))
  assert.equal(e.cursor.nodeBefore!.text, 'a\n\n')
})

test('Shift+Enter in header and body cells inserts a break regardless of the current line', () => {
  const e = editor(makeTable(null, 'first_row', n.caption.create(null, txt('題')), [blankRow(1), blankRow(1)]))
  for (const cell of [n.table_header, n.table_cell]) {
    e.select(cell, 0)
    assert.ok(e.key({ shiftKey: true }))
    assert.ok(e.key({ shiftKey: true }))
    assert.equal(e.cursor.parent.type, cell)
    assert.equal(e.cursor.parent.textContent, '\n\n')
    assert.ok(e.cursor.parent.children.every(child => child.type === n.hard_break))
  }
  e.select(n.caption, 1)
  assert.equal(e.key(), false)
})

test('Enter visits merged table cells once in logical order, and stops in the last cell', () => {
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
  for (const label of ['右', '左', '中', '末尾']) {
    assert.ok(e.key())
    assert.equal(e.cursor.parent.textContent, label)
    assert.equal(e.cursor.parentOffset, 0)
    assert.equal(e.state.doc, source)
  }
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
  assert.equal(e.state, selected)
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

test('keyboard and mobile beforeinput handle empty-block Backspace once per input', () => {
  for (const useKeyDown of [true, false]) {
    const e = editor(p(txt('前')), n.bullet_list.create(null, item(p())))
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
    assert.deepEqual(e.blocks.map(node => node.type), [n.paragraph, n.paragraph])
    assert.equal(e.cursor.parent, e.blocks[1])
    assert.ok(e.backspace())
    assert.deepEqual(e.blocks.map(node => node.textContent), ['前'])
  }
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
      assert.equal(e.backspace(), false)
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
