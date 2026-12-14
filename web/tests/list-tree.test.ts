import assert from 'node:assert/strict'
import { test } from 'node:test'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { TextSelection, type Transaction } from 'prosemirror-state'
import { docToBody } from '../src/editor/adapter.ts'
import { newKey } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import type { BlockNode } from '../src/reader/types.ts'

type Block = BlockNode<true>
type List = Extract<Block, { type: 'list' }>
const p = (text = '') => ({ type: 'paragraph' as const, key: newKey(),
  children: text ? [{ type: 'text' as const, key: newKey(), text }] : [] })
const item = (...children: Block[]): List['children'][number] => ({ type: 'list_item', key: newKey(), children })
const list = (ordered: boolean, ...children: List['children']): List => ({ type: 'list', key: newKey(), ordered, children })

function editor(...children: Block[]) {
  let state = createEditorState({ schema_version: 1, 'doc-root': { type: 'section', anchor: newKey(),
    heading: { level: 1, title: 'Root' }, children } })
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  function pos(block: { key: string }) {
    let found = -1
    state.doc.descendants((node, at) => { if (node.attrs.key === block.key) found = at })
    assert.notEqual(found, -1)
    return found
  }
  return {
    get state() { return state },
    get blocks() { return docToBody(state.doc)['doc-root'].children },
    dispatch, pos,
    remove(...blocks: { key: string }[]) {
      const tr = state.tr
      for (const block of blocks) {
        const from = tr.mapping.map(pos(block))
        tr.delete(from, from + tr.doc.nodeAt(from)!.nodeSize)
      }
      dispatch(tr)
    },
  }
}

for (const ordered of [false, true]) {
  test(`editing adjacent ${ordered ? 'ordered' : 'bullet'} lists joins both sides under the first key in one undo step`, () => {
    const a = item(p('A')), b = p('B'), c = item(p('C'))
    const nested = list(ordered, item(p('child')))
    const middle = item(b, nested)
    const first = list(ordered, a)
    const e = editor(first, list(ordered, middle), list(ordered, c))
    const from = e.pos(b) + 1
    e.dispatch(e.state.tr.setSelection(TextSelection.create(e.state.doc, from + 1)))
    const original = e.state
    e.dispatch(e.state.tr.delete(from, from + 1))
    const empty = { ...middle, children: [{ ...b, children: [] }, nested] }
    assert.deepEqual(e.blocks, [{ ...first, children: [a, empty, c] }])
    assert.equal(e.state.selection.$head.parent.attrs.key, b.key)
    const joined = e.state
    assert.equal(undoDepth(joined), 1)
    assert.ok(undo(joined, e.dispatch))
    assert.ok(e.state.doc.eq(original.doc))
    assert.ok(e.state.selection.eq(original.selection))
    assert.ok(redo(e.state, e.dispatch))
    assert.ok(e.state.doc.eq(joined.doc))
    assert.ok(e.state.selection.eq(joined.selection))
  })
}

test('deleting a separator joins only the exposed lists and stops at another empty paragraph', () => {
  const a = item(p('A')), b = item(p('B'))
  const first = list(true, a), gap = p(), keep = p()
  const untouched = [list(true, item(p('C'))), list(true, item(p('D')))]
  const e = editor(first, gap, list(true, b), keep, ...untouched)
  e.remove(gap)
  assert.deepEqual(e.blocks, [{ ...first, children: [a, b] }, keep, ...untouched])
})

test('deleting a separator between bullet and ordered lists preserves both lists', () => {
  const first = list(false, item(p('A'))), gap = p(), second = list(true, item(p('B')))
  const e = editor(first, gap, second)
  e.remove(gap)
  assert.deepEqual(e.blocks, [first, second])
})

test('a list-only item passes its children to the preceding sibling, joining only matching lists', () => {
  const c = p('C'), d = item(p('D')), gap = p(), f = item(p('F'))
  const before = list(false, d), ordered = list(true, item(p('G')))
  const previous = item(c, before), tail = item(p('H'))
  const outer = list(false, previous, item(gap, list(false, f), ordered), tail)
  const e = editor(outer)
  e.remove(gap)
  const inherited = { ...previous, children: [c, { ...before, children: [d, f] }, ordered] }
  assert.deepEqual(e.blocks, [{ ...outer, children: [inherited, tail] }])
})

test('a first list-only item promotes its children in place with their subtrees and keys', () => {
  const gap = p(), a = item(p('A'), list(false, item(p('child')))), b = item(p('B')), c = item(p('C'))
  const outer = list(true, item(gap, list(true, a, b)), c)
  const e = editor(outer)
  e.remove(gap)
  assert.deepEqual(e.blocks, [{ ...outer, children: [a, b, c] }])
})

test('one transaction normalizes list-only items recursively through multiple levels', () => {
  const gaps = Array.from({ length: 8 }, () => p())
  const leaf = item(p('leaf'))
  let outer = list(false, leaf)
  for (const gap of gaps) outer = list(false, item(gap, outer))
  const e = editor(outer)
  e.remove(...gaps)
  assert.deepEqual(e.blocks, [{ ...outer, children: [leaf] }])
})

test('opening, selecting and editing another paragraph leave pre-existing list shapes intact', () => {
  const a = p('A'), first = list(false, item(list(false, item(a))))
  const second = list(false, item(p('B'))), outside = p('other')
  const e = editor(first, second, outside)
  assert.deepEqual(e.blocks, [first, second, outside])
  e.dispatch(e.state.tr.setSelection(TextSelection.create(e.state.doc, e.pos(a) + 1)))
  assert.deepEqual(e.blocks, [first, second, outside])
  assert.equal(undoDepth(e.state), 0)
  e.dispatch(e.state.tr.insertText('!', e.pos(outside) + 1))
  const edited = { ...outside, children: [{ ...outside.children[0], text: '!other' }] }
  assert.deepEqual(e.blocks, [first, second, edited])
})
