import assert from 'node:assert/strict'
import { test } from 'node:test'
import { closeHistory, history, redo, undo, undoDepth } from 'prosemirror-history'
import { EditorState, TextSelection, type Command, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { inlineCommand, linkCommand, markActive } from '../src/editor/commands.ts'
import { editorInputPlugin } from '../src/editor/editorInput.ts'
import { identityPlugin } from '../src/editor/identity.ts'
import { inlineDeletionPlugin } from '../src/editor/inlineDeletion.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import type { BlockNode, InlineNode } from '../src/reader/types.ts'

type Inline = InlineNode<true>
const text = (value: string, key = newKey()): Inline => ({ type: 'text', text: value, key })
const code = (value: string, key = newKey()): Inline => ({ type: 'code', text: value, key })
const strong = (...children: Inline[]): Inline => ({ type: 'strong', key: newKey(), children })
const links = { internal: 'sarcdoc:01a1cdde-1b0b-7a36-8d65-29143df2e2f1#AAAAAAAAAAA', external: 'https://example.com/' }
const styles = ['code', 'strong', 'emphasis', 'italic', 'small', 'strike'] as const

function editor(children: Inline[], cell = false) {
  const key = newKey()
  const block: BlockNode<true> = cell
    ? { type: 'table', header: { metadata: { key: newKey() }, settings: {} }, body: { rows: [
        { type: 'table_row', key: newKey(), cols: [{ type: 'table_cell', key: newKey(), children: [{ type: 'paragraph', key, children }] }] },
      ] } }
    : { type: 'paragraph', key, children }
  const doc = bodyToDoc({ schema_version: 9, 'doc-root': {
    type: 'section', anchor: newKey(), heading: { level: 1, title: '' }, children: [block],
  } })
  let state = EditorState.create({ doc, plugins: [identityPlugin, history(), inlineDeletionPlugin, editorInputPlugin] })
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  const view = { get state() { return state }, dispatch, composing: false, editable: true } as EditorView
  let start = -1
  doc.descendants((node, pos) => { if (node.attrs.key === key) start = pos + 1 })
  assert.ok(start > 0)
  function select(from: number, to = from) {
    dispatch(state.tr.setSelection(TextSelection.create(state.doc, start + from, start + to)))
  }
  select(0)
  function run(command: Command) { assert.ok(command(state, dispatch)) }
  return {
    get state() { return state },
    get inlines() {
      const block = docToBody(state.doc)['doc-root'].children[0]
      assert.ok(block.type === 'table' || block.type === 'paragraph')
      if (block.type === 'paragraph') return block.children
      const cell = block.body.rows[0].cols[0]
      assert.ok(cell.type === 'table_cell')
      const paragraph = cell.children[0]
      assert.ok(paragraph.type === 'paragraph')
      return paragraph.children
    },
    select, run, dispatch,
    type(value: string) { dispatch(state.tr.insertText(value)) },
    key(key: string, options: Partial<KeyboardEvent> = {}) {
      return editorInputPlugin.props.handleKeyDown!.call(editorInputPlugin, view, { key, ...options } as KeyboardEvent)
    },
    // Match the browser path in prosemirror-view's readDOMChange.
    nativeDelete(from: number, to: number, composing = false) {
      const marks = state.doc.resolve(start + from).marksAcross(state.doc.resolve(start + to))!
      const tr = state.tr.delete(start + from, start + to).ensureMarks(marks)
      if (composing) tr.setMeta('composition', 1)
      dispatch(tr)
    },
    edit(change: () => void) {
      dispatch(closeHistory(state.tr))
      const before = state.doc
      change()
      const after = state.doc
      assert.ok(!after.eq(before))
      assert.ok(bodyToDoc(docToBody(after)).eq(after))
      run(undo)
      assert.ok(state.doc.eq(before))
      run(redo)
      assert.ok(state.doc.eq(after))
    },
  }
}

for (const kind of ['text', ...styles, 'internal', 'external'] as const) {
  test(`${kind} can be added, edited, deleted, undone and redone in paragraphs and cells`, () => {
    for (const cell of [false, true]) {
      const e = editor([], cell)
      e.edit(() => e.type('ab'))
      const leaf = e.inlines[0]
      assert.equal(leaf.type, 'text')
      if (kind !== 'text') {
        const command = kind === 'internal' || kind === 'external' ? linkCommand(links[kind]) : inlineCommand(kind)
        e.select(0, 2)
        e.edit(() => e.run(command))
      }
      const original = e.inlines[0]
      assert.equal(original.type, kind === 'internal' || kind === 'external' ? 'link' : kind)
      if (kind === 'internal' || kind === 'external') {
        assert.ok(original.type === 'link')
        assert.equal(original.href, links[kind])
        e.select(1)
        const href = kind === 'internal' ? links[kind].replace('AAAAAAAAAAA', 'BBBBBBBBBBA') : links[kind] + 'new'
        e.edit(() => e.run(linkCommand(href)))
        assert.deepEqual(e.inlines, [{ ...original, href }])
      }
      const styled = e.inlines[0]
      e.select(1)
      e.edit(() => e.type('字'))
      const edited = 'children' in styled ? { ...styled, children: [text('a字b', leaf.key)] } : { ...styled, text: 'a字b' }
      assert.deepEqual(e.inlines, [edited])
      if (kind !== 'text') {
        e.select(0, 3)
        const remove = kind === 'internal' || kind === 'external' ? linkCommand(null) : inlineCommand(kind)
        e.edit(() => e.run(remove))
        assert.deepEqual(e.inlines, [text('a字b', leaf.key)])
        e.run(undo)
        assert.deepEqual(e.inlines, [edited])
      }
      e.select(3, 0)
      e.edit(() => {
        e.dispatch(e.state.tr.deleteSelection())
        assert.equal(e.state.storedMarks?.length ?? 0, 0)
      })
      assert.equal(e.inlines.length, 0)
      e.type('z')
      assert.equal(e.inlines[0].type, 'text')
      assert.notEqual(e.inlines[0].key, leaf.key)
    }
  })
}

for (const name of styles) {
  test(`Backspace cancels pending ${name} without touching text, an empty paragraph or history`, () => {
    for (const initial of [[], [text('L')], [strong(text('L'))]]) {
      if (name === 'strong' && initial[0]?.type === 'strong') continue
      const e = editor(initial)
      e.select(initial.length)
      const before = e.state
      e.run(inlineCommand(name))
      assert.ok(markActive(e.state, name))
      assert.ok(e.key('Backspace'))
      assert.equal(e.state.doc, before.doc)
      assert.ok(e.state.selection.eq(before.selection))
      assert.equal(undoDepth(e.state), 0)
      assert.ok(!markActive(e.state, name))
      assert.equal(markActive(e.state, 'strong'), initial[0]?.type === 'strong')
      // The next press reaches normal block deletion only in the empty paragraph.
      assert.equal(e.key('Backspace'), initial.length === 0)
      if (!initial.length) assert.equal(e.state.doc.firstChild!.childCount, 1)
    }
  })

  test(`native deletion keeps partial ${name} but clears the last styled grapheme in either direction`, () => {
    for (const backwards of [true, false]) {
      const left = text('L'), right = text('R')
      const e = editor([left, right])
      e.select(1)
      e.run(inlineCommand(name))
      const value = '👩‍💻'
      e.type('a' + value)
      e.select(1)
      e.nativeDelete(1, 2)
      assert.ok(markActive(e.state, name))
      assert.equal(e.key('Backspace'), false)
      if (backwards) e.select(1 + value.length)
      const key = backwards ? 'Backspace' : 'Delete'
      assert.equal(e.key(key), false)
      e.nativeDelete(1, 1 + value.length)
      assert.ok(!markActive(e.state, name))
      e.type('x')
      assert.deepEqual(e.inlines, [text('Lx', left.key), right])
    }
  })
}

test('deleting the inner style preserves the exact surviving outer wrapper, including duplicate types', () => {
  for (const cell of [false, true]) {
    const left = text('左'), right = text('右')
    const outer = strong(left, strong(code('中')), right)
    const e = editor([outer], cell)
    e.select(1, 2)
    e.dispatch(e.state.tr.deleteSelection())
    e.type('新')
    assert.deepEqual(e.inlines, [{ ...outer, children: [text('左新', left.key), right] }])
  }
})

test('nested edits preserve the enclosing link and strong keys through history', () => {
  const outer = strong(text('AB'))
  const link: Inline = { type: 'link', href: links.internal, key: newKey(), children: [outer] }
  const e = editor([link], true)
  e.select(1)
  e.run(inlineCommand('code'))
  e.edit(() => e.type('x'))
  e.select(2)
  e.edit(() => e.type('y'))
  const nested = e.inlines[0]
  assert.ok(nested.type === 'link')
  const bold = nested.children[0]
  assert.ok(bold.type === 'strong')
  assert.equal(bold.key, outer.key)
  assert.equal(bold.children[1].type, 'code')
  e.select(1, 3)
  e.edit(() => e.dispatch(e.state.tr.deleteSelection()))
  assert.deepEqual(e.inlines, [{ ...link, children: [{ ...outer, children: [bold.children[0], bold.children[2]] }] }])
})

test('a distinct adjacent code leaf cannot keep the deleted leaf active', () => {
  const sibling = code('x')
  const e = editor([sibling, code('y')])
  e.select(2)
  e.nativeDelete(1, 2)
  e.type('a')
  assert.deepEqual(e.inlines[0], sibling)
  assert.equal(e.inlines[1].type, 'text')
})

test('typing after deletion leaves a neighboring persisted empty text leaf intact', () => {
  const empty = text('')
  const e = editor([strong(text('x')), empty])
  e.select(1)
  e.nativeDelete(0, 1)
  e.type('y')
  assert.deepEqual(e.inlines[1], empty)
  assert.notEqual(e.inlines[0].key, empty.key)
})

test('hard breaks share the code key across insertion, editing and deletion', () => {
  const leaf = code('ab')
  const e = editor([leaf], true)
  e.select(1)
  e.edit(() => e.dispatch(e.state.tr.replaceSelectionWith(schema.nodes.hard_break.create())))
  assert.deepEqual(e.inlines, [code('a\nb', leaf.key)])
  e.select(1, 2)
  e.edit(() => e.dispatch(e.state.tr.deleteSelection()))
  assert.deepEqual(e.inlines, [leaf])
  e.select(0, 2)
  e.dispatch(e.state.tr.deleteSelection())
  e.type('x')
  assert.equal(e.inlines[0].type, 'text')
})

test('persisted empty leaves and wrappers are individually removable and otherwise retained', () => {
  for (const atom of [text(''), code(''), strong(), strong(strong()), strong(code(''))]) {
    for (const key of ['Backspace', 'Delete']) {
      const left = text('L'), untouched = strong(), right = text('R')
      const e = editor([left, atom, untouched, right], key === 'Delete')
      e.select(4)
      e.type('!')
      assert.deepEqual(e.inlines, [left, atom, untouched, text('R!', right.key)])
      e.select(key === 'Backspace' ? 2 : 1)
      e.edit(() => assert.ok(e.key(key)))
      assert.deepEqual(e.inlines, [left, untouched, text('R!', right.key)])
      e.type('a')
      assert.deepEqual(e.inlines, [text('La', left.key), untouched, text('R!', right.key)])
    }
  }
})

test('IME, modified keys, selection moves and composition transactions bypass pending-style cancellation', () => {
  const e = editor([text('L'), code('')])
  e.select(1)
  e.run(inlineCommand('strong'))
  for (const options of [{ isComposing: true }, { keyCode: 229 }, { ctrlKey: true }, { defaultPrevented: true }]) {
    assert.equal(e.key('Backspace', options), false)
    assert.equal(e.key('Delete', options), false)
  }
  assert.ok(markActive(e.state, 'strong'))
  e.select(0)
  assert.equal(e.key('Backspace'), false)
  const ime = editor([code('あ')])
  ime.select(1)
  ime.nativeDelete(0, 1, true)
  assert.ok(markActive(ime.state, 'code'))
})
