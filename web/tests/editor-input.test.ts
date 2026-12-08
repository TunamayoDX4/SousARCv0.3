import assert from 'node:assert/strict'
import { test } from 'node:test'
import { history, redo, undo } from 'prosemirror-history'
import type { Mark, Node as PMNode, NodeType } from 'prosemirror-model'
import { EditorState, NodeSelection, TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { editorInputPlugin } from '../src/editor/editorInput.ts'
import { identityPlugin } from '../src/editor/identity.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { blankRow, makeTable } from '../src/editor/tableModel.ts'

const n = schema.nodes
const props = editorInputPlugin.props
const events = props.handleDOMEvents!
const txt = (s: string, marks?: readonly Mark[]) => schema.text(s, marks)
const br = () => n.hard_break.create()
const p = (...nodes: PMNode[]) => n.paragraph.create(null, nodes)
const item = (...blocks: PMNode[]) => n.list_item.create(null, blocks)

function editor(...children: PMNode[]) {
  const doc = n.doc.create(null, n.root_section.create(null, [n.root_heading.create(null, txt('Root')), ...children]))
  let state = EditorState.create({ doc, plugins: [identityPlugin, history(), editorInputPlugin] })
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  dispatch(state.tr.setNodeAttribute(0, 'anchor', newKey()).setMeta('addToHistory', false))
  const view = { get state() { return state }, dispatch, composing: false, editable: true } as EditorView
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
    get state() { return state }, get root() { return state.doc.child(0) },
    get cursor() { return state.selection.$from },
    get blocks() { return state.doc.child(0).children.slice(1) },
    type(text: string) { dispatch(state.tr.insertText(text)) },
    range(from: number, to: number) { dispatch(state.tr.setSelection(TextSelection.create(state.doc, from, to))) },
  }
}

test('Enter inserts a marked hard break and keeps the active marks, including stored marks', () => {
  const strong = schema.marks.strong.create({ key: newKey(), depth: 0 })
  const e = editor(p(txt('ab', [strong]), txt('cd')))
  e.select(n.paragraph, 2)
  assert.ok(e.key())
  assert.equal(e.blocks[0].child(1).type, n.hard_break)
  assert.ok(strong.isInSet(e.blocks[0].child(1).marks))
  e.type('x')
  assert.equal(e.blocks[0].textContent, 'ab\nxcd')
  assert.ok(strong.isInSet(e.cursor.nodeBefore!.marks))
  e.dispatch(e.state.tr.setStoredMarks([]))
  assert.ok(e.key())
  assert.equal(e.cursor.nodeBefore!.type, n.hard_break)
  assert.ok(!strong.isInSet(e.cursor.nodeBefore!.marks))
})

test('a logical blank line consumes its whitespace and delimiters, retaining the text on both sides', () => {
  const quote = n.quote.create(null, p(txt('左'), br(), txt(' \t　'), br(), txt('右'), br(), txt('末')))
  for (const offset of [2, 3, 5]) {
    const e = editor(quote)
    const key = e.blocks[0].child(0).attrs.key
    e.select(n.paragraph, offset)
    assert.ok(e.key())
    assert.deepEqual(e.blocks[0].children.map(node => node.textContent), ['左', '右\n末'])
    assert.equal(e.blocks[0].child(0).attrs.key, key)
    assert.equal(e.cursor.parent, e.blocks[0].child(1))
    assert.equal(e.cursor.parentOffset, 0)
  }
  const e = editor(p(txt('折り返しの長い本文'.repeat(30))))
  e.select(n.paragraph, 50)
  assert.ok(e.key())
  assert.equal(e.blocks.length, 1)
  assert.equal(e.cursor.nodeBefore!.type, n.hard_break)
  assert.ok(e.key({ shiftKey: true }))
  assert.equal(e.blocks.length, 2)
})

test('sibling paragraph selections replace in one edit, preserving the first key and the trailing text', () => {
  for (const shiftKey of [false, true]) {
    const e = editor(p(txt('abc')), p(txt('del')), p(txt('xyz')))
    const original = e.state.doc
    e.range(e.position(n.paragraph) + 2, e.position(n.paragraph, 2) + 2)
    const selection = e.state.selection
    assert.ok(e.key({ shiftKey }))
    assert.deepEqual(e.blocks.map(node => node.textContent), shiftKey ? ['a', 'yz'] : ['a\nyz'])
    assert.equal(e.blocks[0].attrs.key, original.child(0).child(1).attrs.key)
    assert.equal(e.cursor.parentOffset, shiftKey ? 0 : 2)
    assert.ok(undo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(original))
    assert.ok(e.state.selection.eq(selection))
  }
})

test('Enter in a list inserts a break, splits after a blank line, then exits an empty item', () => {
  const e = editor(n.ordered_list.create(null, item(p(txt('項目')))))
  e.select(n.paragraph, 2)
  assert.ok(e.key())
  assert.equal(e.cursor.nodeBefore!.type, n.hard_break)
  e.type('　')
  assert.ok(e.key())
  assert.equal(e.blocks[0].childCount, 2)
  assert.equal(e.blocks[0].textContent, '項目')
  assert.equal(e.cursor.parent, e.blocks[0].child(1).child(0))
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
  assert.deepEqual(e.blocks[0].children.map(i => i.children.map(p => p.textContent)), [['a'], ['b', 'c']])
  e.select(n.paragraph, 0, 1)
  assert.ok(e.key({ shiftKey: true }))
  assert.deepEqual(e.blocks[0].children.map(i => i.children.map(p => p.textContent)), [['a'], [''], ['b', 'c']])
  const nested = editor(n.bullet_list.create(null, item(p(txt('外')), n.ordered_list.create(null, item(p())))))
  nested.select(n.paragraph, 0, 1)
  assert.ok(nested.key({ shiftKey: true }))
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
      assert.ok(e.key())
      assert.equal(e.cursor.parent.type, n.paragraph)
      assert.equal(e.cursor.parentOffset, 0)
      assert.equal(e.cursor.node(-1).attrs.anchor, anchor)
      assert.equal(e.cursor.node(-1).child(0).textContent, source.slice(0, offset))
      assert.equal(e.cursor.parent.textContent, source.slice(offset))
    }
  }
})

test('code receives a literal LF and header/body cells receive repeated inline breaks', () => {
  const e = editor(n.code_block.create(null, txt('a')), makeTable(null, 'first_row', n.caption.create(null, txt('題')), [blankRow(1), blankRow(1)]))
  e.select(n.code_block, 1)
  assert.ok(e.key())
  assert.equal(e.cursor.nodeBefore!.text, 'a\n')
  for (const cell of [n.table_header, n.table_cell]) {
    e.select(cell, 0)
    assert.ok(e.key())
    assert.ok(e.key({ shiftKey: true }))
    assert.equal(e.cursor.parent.type, cell)
    assert.equal(e.cursor.parent.textContent, '\n\n')
    assert.ok(e.cursor.parent.children.every(child => child.type === n.hard_break))
  }
  e.select(n.caption, 1)
  assert.equal(e.key(), false)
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
    assert.equal(guarded.blocks[0].type, n.paragraph)
    assert.equal(guarded.cursor.nodeBefore!.type, n.hard_break)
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
  assert.equal(e.blocks[0].textContent, '# t\nest')
  const list = editor(n.bullet_list.create(null, item(p(txt('# test')))))
  list.select(n.paragraph, 6)
  assert.ok(list.key())
  assert.equal(list.cursor.parent.textContent, '# test\n')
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
  assert.ok(e.key())
  assert.deepEqual(e.blocks.map(node => node.textContent), ['引用', '', '末'])
  assert.equal(e.cursor.parent, e.blocks[1])
  assert.ok(undo(e.state, e.dispatch))
  assert.ok(e.state.doc.eq(source))
  assert.ok(e.state.selection.eq(selected))
})

test('keyboard and mobile beforeinput apply Enter once in either order', () => {
  const e = editor(p(txt('a')))
  e.select(n.paragraph, 1)
  assert.ok(e.key())
  assert.ok(e.beforeinput('insertParagraph'))
  assert.equal(e.cursor.parent.textContent, 'a\n')
  events.keyup!.call(editorInputPlugin, e.view, {} as KeyboardEvent)
  e.type('b')
  assert.ok(e.beforeinput('insertLineBreak'))
  assert.deepEqual(e.blocks.map(node => node.textContent), ['a\nb', ''])
  // ProseMirror's iOS fallback creates a key event with no DOM target.
  assert.ok(props.handleKeyDown!.call(editorInputPlugin, e.view, { key: 'Enter', target: null } as KeyboardEvent))
  assert.deepEqual(e.blocks.map(node => node.textContent), ['a\nb', ''])
  assert.ok(e.beforeinput('insertParagraph'))
  assert.equal(e.blocks.length, 3)
  assert.equal(e.beforeinput('insertFromPaste'), false)
})
