import assert from 'node:assert/strict'
import { test } from 'node:test'
import { TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { docToBody } from '../src/editor/adapter.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import type { BlockNode } from '../src/reader/types.ts'

type List = Extract<BlockNode<true>, { type: 'list' }>
const list = (ordered: boolean, ...children: List['children']): List =>
  ({ type: 'list', ordered, key: newKey(), children })
const item = (text: string, ...nested: List[]): List['children'][number] => ({
  type: 'list_item', key: newKey(), children: [
    { type: 'paragraph', key: newKey(), children: text ? [{ type: 'text', key: newKey(), text }] : [] }, ...nested,
  ],
})

function editor(initial: List) {
  let state = createEditorState({ schema_version: 9, 'doc-root': {
    type: 'section', anchor: newKey(), heading: { level: 1, title: 'Root' }, children: [initial],
  } })
  const dispatch = (tr: Transaction) => { state = state.apply(tr) }
  const view = { get state() { return state }, dispatch, editable: true, composing: false } as EditorView
  const n = schema.nodes
  function paragraphs() {
    const positions: number[] = []
    state.doc.descendants((node, pos, parent) => {
      if (node.type === n.paragraph && parent?.type === n.list_item) positions.push(pos + 1)
    })
    return positions
  }
  function select(index: number, offset = 0) {
    dispatch(state.tr.setSelection(TextSelection.create(state.doc, paragraphs()[index] + offset)))
  }
  function press(key: 'Tab' | 'Shift+Tab' | 'Enter' | 'Backspace' | 'Delete') {
    const shiftKey = key === 'Shift+Tab'
    const event = { key: shiftKey ? 'Tab' : key, shiftKey } as KeyboardEvent
    assert.ok(state.plugins.some(p => p.props.handleDOMEvents?.keydown?.call(p, view, event)) ||
      state.plugins.some(p => p.props.handleKeyDown?.call(p, view, event)), key)
    const { doc, selection } = state
    doc.check()
    assert.ok(selection instanceof TextSelection && selection.empty)
    assert.equal(selection.$head.parent.type.name, 'paragraph')
    const body = docToBody(doc)
    assert.ok(createEditorState(body).doc.eq(doc), 'SSDF reload')
    const keys = new Set<string>()
    doc.descendants((node, _pos, parent, index) => {
      if (node.type === n.root_heading) return false
      const key = node.isText ? schema.marks.text_key.isInSet(node.marks)?.attrs.key : node.attrs.key ?? node.attrs.anchor
      assert.ok(key && !keys.has(key), `missing or duplicate ${node.type.name} key`)
      keys.add(key)
      if (node.type === n.list_item) assert.equal(node.firstChild?.type.name, 'paragraph')
      if (node.type === n.bullet_list || node.type === n.ordered_list) {
        assert.ok(node.childCount && (!index || parent!.child(index - 1).type !== node.type))
      }
      return true
    })
    return body['doc-root'].children
  }
  return { select, press, paragraphs, get doc() { return state.doc }, get cursor() { return state.selection.$head } }
}

test('Enter at either edge inserts a sibling, and Delete rejoins just that pair', () => {
  for (const ordered of [false, true]) {
    for (const values of [['A'], ['A', 'B', 'C']]) {
      for (const index of values.keys()) for (const offset of [0, 1]) {
        const e = editor(list(ordered, ...values.map(value => item(value))))
        e.select(index, offset)
        e.press('Enter')
        const inserted = values.toSpliced(index + offset, 0, '')
        assert.deepEqual(e.cursor.node(-2).children.map(i => i.textContent), inserted)
        assert.deepEqual([e.cursor.index(-2), e.cursor.parentOffset], [index + 1, 0])
        e.select(index, offset)
        e.press('Delete')
        assert.deepEqual(e.cursor.node(-2).children.map(i => i.textContent), values)
        assert.deepEqual([e.cursor.index(-2), e.cursor.parentOffset], [index, offset])
      }
    }
  }
})

test('Tab and Shift+Tab at every sibling position keep reading order and item identity', () => {
  for (const ordered of [false, true]) for (const values of [['A'], ['A', 'B', 'C']]) {
    const items = values.map(value => item(value))
    for (const index of values.keys()) {
      const child = list(!ordered, ...items)
      const outer = list(ordered, item('P', child), item('Z'))
      for (const key of ['Tab', 'Shift+Tab'] as const) {
        const e = editor(outer)
        e.select(index + 1, 1)
        const before = e.doc
        e.press(key)
        assert.equal(e.doc.textContent, before.textContent)
        assert.equal(e.cursor.node(-1).attrs.key, items[index].key)
        assert.equal(e.cursor.parentOffset, 1)
        if (key === 'Tab') {
          if (!index) assert.equal(e.doc, before)
          else assert.equal(e.cursor.node(-3).attrs.key, items[index - 1].key)
        } else {
          assert.equal(e.cursor.depth, 4)
          assert.equal(e.cursor.index(-2), 1)
          assert.equal(e.cursor.node(-1).textContent, values.slice(index).join(''))
        }
      }
    }
  }
})

test('Backspace on a first, middle, last or sole empty parent preserves keyed subtrees and list kinds', () => {
  for (const ordered of [false, true]) for (const mixed of [false, true]) {
    const left = list(ordered, item('B'))
    const child = list(mixed ? !ordered : ordered, item('C', list(!ordered, item('D'))), item('E'))
    const a = item('A', left), blank = item('', child), z = item('Z')
    const nested = mixed ? [left, child] : [{ ...left, children: [...left.children, ...child.children] }]
    const merged = { ...a, children: [a.children[0], ...nested] }
    const middle = list(ordered, a, blank, z), last = list(ordered, a, blank)
    const first = list(ordered, blank, z), only = list(ordered, blank)
    for (const [initial, index, expected, caret] of [
      [middle, 2, [{ ...middle, children: [merged, z] }], ['B', 1]],
      [last, 2, [{ ...last, children: [merged] }], ['B', 1]],
      [first, 0, mixed ? [child, { ...first, children: [z] }] : [{ ...first, children: [...child.children, z] }], ['C', 0]],
      [only, 0, mixed ? [child] : [{ ...only, children: child.children }], ['C', 0]],
    ] as const) {
      const e = editor(initial)
      e.select(index)
      assert.deepEqual(e.press('Backspace'), expected)
      assert.deepEqual([e.cursor.parent.textContent, e.cursor.parentOffset], caret)
    }
  }
})

test('Tab and Shift+Tab move an entire branch three levels and back without changing keys', () => {
  for (const ordered of [false, true]) {
    const branch = item('DE', list(!ordered, item('F')))
    const initial = list(ordered, item('A', list(ordered, item('B', list(ordered, item('C'))))), branch, item('G'))
    const e = editor(initial)
    e.select(3, 1)
    for (const depth of [6, 8, 10, 8, 6, 4]) {
      const blocks = e.press(depth > e.cursor.depth ? 'Tab' : 'Shift+Tab')
      assert.deepEqual([e.cursor.depth, e.cursor.node(-1).attrs.key, e.cursor.parentOffset], [depth, branch.key, 1])
      assert.equal(e.cursor.node(-1).textContent, 'DEF')
      if (depth === 4) assert.deepEqual(blocks, [initial])
    }
  }
})

test('repeated Enter adds empty siblings and removing the lifted last blank returns its children', () => {
  const inner = list(true, item('B'), item('C'))
  const e = editor(list(false, item('A', inner)))
  e.select(1, 1)
  for (let i = 1; i <= 2; i++) {
    e.press('Enter')
    const siblings = e.cursor.node(-2)
    assert.deepEqual([siblings.attrs.key, e.cursor.index(-2), e.cursor.parentOffset], [inner.key, i, 0])
    assert.deepEqual(siblings.children.map(node => node.textContent), ['B', ...Array(i).fill(''), 'C'])
  }
  const before = e.doc
  e.press('Enter')
  e.press('Shift+Tab')
  assert.equal(e.cursor.depth, 4)
  assert.equal(e.cursor.node(-1).textContent, 'C')
  e.press('Backspace')
  assert.ok(e.doc.eq(before))
})

test('seeded list edits keep the original paragraphs in reading order', () => {
  let seed = 0x51df
  const pick = (length: number) => (seed = seed * 16807 % 2147483647) % length
  const e = editor(list(true, item('A', list(false, item('B'), item('C'))), item('D'), item('E')))
  const content = () => e.paragraphs().map(pos => e.doc.resolve(pos).parent).filter(p => p.textContent).map(p => p.toJSON())
  const original = content()
  for (let i = 0; i < 64; i++) {
    const positions = e.paragraphs()
    const index = pick(positions.length)
    const paragraph = e.doc.resolve(positions[index]).parent
    e.select(index, paragraph.content.size)
    const keys = ['Tab', e.cursor.depth > 4 ? 'Shift+Tab' : 'Tab', paragraph.textContent ? 'Enter' : 'Backspace'] as const
    const key = keys[pick(keys.length)]
    e.press(key)
    assert.deepEqual(content(), original, `step ${i}: ${key} at item ${index}`)
  }
})
