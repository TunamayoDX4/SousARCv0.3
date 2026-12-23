import assert from 'node:assert/strict'
import { test } from 'node:test'
import { history, redo, redoDepth, undo, undoDepth } from 'prosemirror-history'
import type { Node as PMNode } from 'prosemirror-model'
import { EditorState, TextSelection, type Command, type Transaction } from 'prosemirror-state'
import type { DecorationSet, EditorView } from 'prosemirror-view'
import { framePlugin, insertFrame, revealEditorAnchor, toggleFold, updateFrame } from '../src/editor/blockFrames.ts'
import { scrollEditorAnchor } from '../src/editor/editorAnchors.ts'
import { editorInputPlugin } from '../src/editor/editorInput.ts'
import { frameSpecs } from '../src/editor/frameSpecs.ts'
import { schema } from '../src/editor/schema.ts'
import type { AnchorRequest } from '../src/reader/tabs.ts'

const n = schema.nodes
const key = (value: number) => Buffer.from([0, 0, 0, 0, 0, 0, 0, value]).toString('base64url')
const p = (text = '') => n.paragraph.create(null, text ? schema.text(text) : null)
const section = (anchor: string, ...children: PMNode[]) =>
  n.section.create({ anchor }, [n.heading.create({ level: 2 }, schema.text('節')), ...children])
const collapse = { type: 'collapse', title: null, default_close: true } as const
const box = { type: 'box', title: null, kind: 'important' } as const

// Exercise the NodeView click handlers without a browser dependency.
class ElementStub extends EventTarget {
  tagName: string
  children: ElementStub[] = []
  attrs = new Map<string, string>()
  classList = { add() {} }
  textContent = ''
  hidden = false
  constructor(tagName: string) {
    super()
    this.tagName = tagName
  }
  append(...children: ElementStub[]) { this.children.push(...children) }
  setAttribute(name: string, value: string) { this.attrs.set(name, value) }
  removeAttribute(name: string) { this.attrs.delete(name) }
}

function editor(...children: PMNode[]) {
  const root = n.root_section.create({ anchor: key(1) }, [n.root_heading.create(null, schema.text('本文')), ...children])
  let state = EditorState.create({ doc: n.doc.create(null, root), plugins: [history(), framePlugin, editorInputPlugin] })
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  const view = {
    get state() { return state }, dispatch, editable: true, composing: false,
    dom: { ownerDocument: { createElement: (tag: string) => new ElementStub(tag) } },
  } as unknown as EditorView
  const run = (command: Command) => command(state, dispatch, view)
  function at(type: string, index = 0) {
    let found: number | undefined
    state.doc.descendants((node, pos) => {
      if (node.type.name === type && index-- === 0) found = pos
    })
    assert.notEqual(found, undefined, type)
    return found!
  }
  function nodeView(type: string, index = 0) {
    const pos = at(type, index)
    const node = state.doc.nodeAt(pos)!
    const set = framePlugin.props.decorations!.call(framePlugin, state) as DecorationSet
    const decorations = set.find(pos, pos + node.nodeSize).filter(decoration =>
      decoration.from === pos && decoration.to === pos + node.nodeSize)
    const result = framePlugin.props.nodeViews![type](node, view, () => at(type, index), decorations, set)
    return result.dom as unknown as ElementStub
  }
  function toggle(type: string, index = 0) {
    if (type.endsWith('heading')) return toggleFold(view, at(type, index) - 1)
    const button = nodeView(type, index).children[0]
    assert.equal(button.tagName, 'button')
    assert.equal(button.hidden, false)
    button.dispatchEvent(new Event('click'))
  }
  function select(anchor: number, head = anchor) {
    dispatch(state.tr.setSelection(TextSelection.create(state.doc, anchor, head)))
  }
  function press(key: string, shiftKey = false) {
    const event = { key, shiftKey } as KeyboardEvent
    return editorInputPlugin.props.handleDOMEvents!.keydown!.call(editorInputPlugin, view, event) ||
      editorInputPlugin.props.handleKeyDown!.call(editorInputPlugin, view, event)
  }
  return { view, dispatch, run, at, nodeView, toggle, select, press,
    get state() { return state },
    get blocks() { return state.doc.firstChild!.children.slice(1) },
    expanded(type: string, index = 0) {
      if (!type.endsWith('heading')) return nodeView(type, index).children[0].attrs.get('aria-expanded')
      const pos = at(type, index)
      const set = framePlugin.props.decorations!.call(framePlugin, state) as DecorationSet
      const widget = set.find(pos, pos).find(d => d.from === pos && d.to === pos)
      assert.ok(widget)
      return String(!widget.spec.folded)
    },
  }
}

test('schema entry allows nested frames and serializes an explicit title separately from child blocks', () => {
  const inner = n.box.create({ key: key(2), kind: 'tip', title: '補記' }, p('内容'))
  const outer = n.collapse.create({ key: key(3), default_close: false }, inner)
  outer.check()
  const serialized = frameSpecs.collapse.toDOM!(outer)
  assert.deepEqual(serialized, ['div', {
    class: 'reader-frame reader-collapse', 'data-frame': 'collapse', 'data-ssdf-key': key(3),
    'data-title': null, 'data-kind': null, 'data-default-close': 'false',
  }, ['div', { class: 'reader-frame-title' }, '詳細'], ['div', { class: 'reader-frame-body' }, 0]])
  const rule = frameSpecs.box.parseDOM![0]
  assert.equal(rule.contentElement, ':scope > .reader-frame-body')
  assert.deepEqual(rule.getAttrs!({
    querySelector: () => ({}),
    dataset: { ssdfKey: key(2), kind: 'tip', title: '補記' },
  } as unknown as HTMLElement), { key: key(2), kind: 'tip', title: '補記' })
})

test('wrap and unwrap whole sibling paragraphs while mapping a backwards selection and keeping keys', () => {
  const styled = n.paragraph.create({ key: key(2) }, schema.text('abc', [schema.marks.strong.create({ key: key(3) })]))
  const e = editor(styled, p('def'), p('after'))
  e.select(e.at('paragraph', 1) + 2, e.at('paragraph') + 2)
  const before = e.state.selection
  const original = e.state.doc
  assert.equal(e.run(insertFrame(box)), true)
  assert.deepEqual(e.blocks[0].children, [styled, original.firstChild!.child(2)])
  assert.equal(e.blocks[0].attrs.kind, 'important')
  assert.equal(e.state.selection.anchor, before.anchor + 1)
  assert.equal(e.state.selection.head, before.head + 1)
  assert.equal(e.run(updateFrame(e.at('box'), { ...box, title: '改題', kind: 'note' })), true)
  assert.equal(e.blocks[0].attrs.title, '改題')
  assert.equal(e.blocks[0].attrs.kind, 'note')
  assert.equal(undoDepth(e.state), 2)
  assert.equal(e.run(updateFrame(e.at('box'), null)), true)
  assert.ok(e.state.doc.eq(original))
  assert.ok(e.state.selection.eq(before))
  assert.equal(e.run(undo), true)
  assert.equal(e.blocks[0].attrs.title, '改題')
  assert.equal(e.run(undo), true)
  assert.equal(e.blocks[0].attrs.title, null)
  assert.equal(e.run(undo), true)
  assert.ok(e.state.doc.eq(original))
})

test('inserting without a selection creates an editable empty paragraph and isolates undo from typing', () => {
  const e = editor(p('一'))
  e.select(e.at('paragraph') + 2)
  assert.equal(e.run(insertFrame(collapse)), true)
  assert.deepEqual(e.blocks.map(node => node.type.name), ['paragraph', 'collapse'])
  assert.equal(e.expanded('collapse'), 'true')
  assert.equal(e.blocks[1].attrs.default_close, true)
  assert.equal(e.state.selection.$head.parent, e.blocks[1].firstChild)
  e.dispatch(e.state.tr.insertText('書き足し'))
  assert.equal(undoDepth(e.state), 2)
  assert.equal(e.run(undo), true)
  assert.equal(e.blocks[1].textContent, '')
  assert.equal(e.run(undo), true)
  assert.equal(e.blocks.length, 1)
  assert.equal(e.run(redo), true)
  assert.equal(e.blocks[1].type, n.collapse)
})

test('commands reject selections across different parents or intervening blocks and invalid settings', () => {
  const e = editor(p('a'), section(key(2), p('b')), p('c'))
  for (const next of [1, 2]) {
    e.select(e.at('paragraph') + 1, e.at('paragraph', next) + 2)
    assert.equal(e.run(insertFrame(box)), false)
  }
  assert.equal(e.run(insertFrame({ ...box, title: '二\n行' })), false)
  assert.equal(e.run(updateFrame(e.at('section'), null)), false)
  assert.equal(e.run(updateFrame(-1, box)), false)
  assert.equal(undoDepth(e.state), 0)
})

test('closing and opening collapse blocks changes only view state and moves a hidden selection after the frame', () => {
  const e = editor(n.collapse.create({ key: key(2) }, p('本文')), p('後続'))
  e.select(e.at('paragraph') + 2)
  e.dispatch(e.state.tr.insertText('試'))
  e.run(undo)
  const doc = e.state.doc
  assert.equal(redoDepth(e.state), 1)
  e.toggle('collapse')
  const view = e.nodeView('collapse')
  assert.equal(view.attrs.get('data-frame'), 'collapse')
  assert.equal(view.children[0].textContent, '詳細')
  assert.equal(view.children[0].attrs.get('aria-expanded'), 'false')
  assert.equal(view.children[1].hidden, true)
  assert.equal(e.state.selection.head, e.at('paragraph', 1) + 1)
  const selection = e.state.selection
  e.toggle('collapse')
  assert.equal(e.expanded('collapse'), 'true')
  assert.equal(e.state.doc, doc)
  assert.equal(e.state.selection.eq(selection), true)
  assert.equal(redoDepth(e.state), 1)
  assert.equal(e.run(redo), true)
  assert.equal(e.blocks[0].textContent, '本試文')
})

test('root and nested headings move hidden selections to the title and remember independent folds', () => {
  const e = editor(section(key(2), p('節内')), p('外'))
  e.select(e.at('paragraph') + 1)
  const doc = e.state.doc
  e.toggle('heading')
  assert.equal(e.state.selection.$head.parent.type, n.heading)
  assert.equal(e.state.selection.$head.parentOffset, '節'.length)
  assert.equal(e.press('Delete'), true)
  e.toggle('root_heading')
  assert.equal(e.state.selection.$head.parent.type, n.root_heading)
  assert.equal(e.state.selection.$head.parentOffset, '本文'.length)
  assert.equal(e.press('Delete'), true)
  assert.equal(e.expanded('root_heading'), 'false')
  e.toggle('root_heading')
  assert.equal(e.expanded('heading'), 'false')
  assert.equal(e.state.doc, doc)
  assert.equal(undoDepth(e.state), 0)
  e.select(e.at('paragraph') + 1)
  assert.equal(e.expanded('heading'), 'true')
})

test('anchor reveal opens only the ancestors of a heading or table and preserves the selection', () => {
  const table = n.table.create({ anchor: key(4) }, n.table_body.create())
  const e = editor(n.collapse.create(null, section(key(2), n.box.create(null, [table, section(key(3), p())]))))
  e.toggle('heading', 1)
  e.toggle('heading')
  e.toggle('collapse')
  e.toggle('root_heading')
  const { doc, selection } = e.state
  revealEditorAnchor(e.view, key(3))
  assert.equal(e.expanded('root_heading'), 'true')
  assert.equal(e.expanded('collapse'), 'true')
  assert.equal(e.expanded('heading'), 'true')
  assert.equal(e.expanded('heading', 1), 'false')

  e.toggle('collapse')
  revealEditorAnchor(e.view, key(5))
  assert.equal(e.expanded('collapse'), 'false')
  revealEditorAnchor(e.view, key(4))
  assert.equal(e.expanded('collapse'), 'true')
  assert.equal(e.expanded('heading', 1), 'false')
  assert.equal(e.state.doc, doc)
  assert.ok(e.state.selection.eq(selection))
})

test('a converted heading keeps its key as a source paragraph but loses its ordinary link until Undo', () => {
  const anchor = key(2)
  const e = editor(n.collapse.create(null, n.section.create({ anchor }, n.heading.create())))
  assert.equal(revealEditorAnchor(e.view, anchor), e.at('section'))
  e.select(e.at('heading') + 1)
  assert.equal(e.press('Backspace'), true)
  assert.equal(e.blocks[0].firstChild?.attrs.key, anchor)
  e.toggle('collapse')
  e.toggle('root_heading')
  const { doc, selection } = e.state
  assert.equal(undoDepth(e.state), 1)
  assert.equal(revealEditorAnchor(e.view, anchor), undefined)
  assert.equal(e.expanded('root_heading'), 'false')
  assert.equal(e.expanded('collapse'), 'false')
  assert.equal(revealEditorAnchor(e.view, anchor, false, 'source'), e.at('paragraph'))
  assert.equal(e.expanded('root_heading'), 'true')
  assert.equal(e.expanded('collapse'), 'true')
  assert.equal(e.state.doc, doc)
  assert.ok(e.state.selection.eq(selection))
  assert.equal(undoDepth(e.state), 1)
  assert.equal(e.run(undo), true)
  assert.equal(revealEditorAnchor(e.view, anchor), e.at('section'))
})

test('anchor kinds limit authored source and insertion positions even during body search', () => {
  const ref = { kind: 'import', document: '01900123-4567-7000-8000-000000000001',
    export_id: '01900123-4567-7000-8000-000000000002' }
  const table = n.table.create({ anchor: key(4) }, n.table_body.create(null, n.table_row.create({ key: key(5) }, [
    n.table_cell.create({ key: key(6) }, n.inline_reference.create({ key: key(11), ref })),
    n.table_header.create({ key: key(7) }),
    n.function_cell.create({ key: key(8), formula: { language_version: 2, source: '1' } }, n.function_value.create()),
  ])))
  const e = editor(n.collapse.create({ key: key(12) }, [
    section(key(2), n.paragraph.create({ key: key(3) }, n.inline_reference.create({ key: key(10), ref })), table),
    n.block_reference.create({ key: key(9), ref }),
  ]))
  const cases: [number, string, AnchorRequest['target'][]][] = [
    [1, 'root_section', [undefined, 'source']],
    [2, 'section', [undefined, 'source']],
    [3, 'paragraph', ['source']],
    [4, 'table', [undefined, 'source']],
    [5, 'table_row', []],
    [6, 'table_cell', ['source']],
    [7, 'table_header', ['source']],
    [8, 'function_cell', []],
    [9, 'block_reference', ['insertion']],
    [10, 'inline_reference', ['insertion']],
    [11, 'inline_reference', ['insertion']],
    [12, 'collapse', []],
  ]
  for (const kind of [undefined, 'source', 'insertion'] as const) {
    for (const [value, type, allowed] of cases) {
      const matches = allowed.includes(kind)
      if (e.expanded('collapse') === 'true') e.toggle('collapse')
      const previous = e.state
      const pos = revealEditorAnchor(e.view, key(value), true, kind)
      assert.equal(pos !== undefined, matches, `${kind}: ${type}`)
      if (matches) {
        const node = e.state.doc.nodeAt(pos!)!
        assert.equal(node.type.name, type)
        assert.equal(node.attrs.anchor ?? node.attrs.key, key(value))
        assert.equal(e.expanded('collapse'), 'true')
      } else {
        assert.equal(e.expanded('collapse'), 'false')
        assert.equal(e.state, previous)
      }
      assert.ok(e.state.selection.eq(previous.selection))
      assert.equal(e.state.doc, previous.doc)
      assert.equal(undoDepth(e.state), 0)
    }
  }
})

test('fold positions map through sibling edits and updating a closed frame leaves its body closed', () => {
  const e = editor(p('Before'), n.collapse.create({ key: key(2) }, p('Inside')))
  e.toggle('collapse')
  e.select(e.at('paragraph') + 2)
  e.dispatch(e.state.tr.insertText('a'))
  assert.equal(e.expanded('collapse'), 'false')
  assert.equal(e.run(updateFrame(e.at('collapse'), { ...collapse, title: '題', default_close: false })), true)
  assert.equal(e.expanded('collapse'), 'false')
  assert.equal(e.nodeView('collapse').children[0].textContent, '題')
  assert.equal(e.blocks[1].attrs.key, key(2))
  assert.equal(e.run(updateFrame(e.at('collapse'), null)), true)
  assert.equal(e.blocks[1].type, n.paragraph)
  assert.equal(e.run(undo), true)
  assert.equal(e.expanded('collapse'), 'true')
})

test('scroll waits when an anchored element has no layout box', () => {
  let scrolls = 0
  let shown = false
  const surface = {
    isConnected: true, getClientRects: () => [{}],
    querySelector: () => ({ getClientRects: () => shown ? [{}] : [], scrollIntoView: () => scrolls++ }),
  } as unknown as HTMLElement
  assert.equal(scrollEditorAnchor(surface, key(1)), 'hidden')
  shown = true
  assert.equal(scrollEditorAnchor(surface, key(1)), 'scrolled')
  assert.equal(scrolls, 1)
})

test('both frame types support hard breaks, splitting, deleting empty paragraphs and Markdown conversion', () => {
  for (const type of ['collapse', 'box'] as const) {
    const e = editor(n[type].create(null, [p('text'), p('suffix')]))
    e.select(e.at('paragraph') + 3, e.at('paragraph', 1) + 3)
    assert.equal(e.press('Enter', true), true)
    assert.equal(e.blocks[0].firstChild!.textContent, 'te\nffix')
    assert.equal(e.press('Enter'), true)
    assert.deepEqual(e.blocks[0].children.map(node => node.textContent), ['te\n', 'ffix'])
    e.select(e.at('paragraph', 1) + 5)
    assert.equal(e.press('Enter'), true)
    assert.equal(e.press('Backspace'), true)
    assert.deepEqual(e.blocks[0].children.map(node => node.textContent), ['te\n', 'ffix'])

    for (const [source, result] of [['## 中見出し', 'section'], ['- 箇条書き', 'bullet_list'], ['---', 'horizontal_rule']]) {
      const e = editor(n[type].create(null, p(source)))
      e.select(e.at('paragraph') + 1 + source.length)
      assert.equal(e.press('Enter'), true)
      assert.equal(e.blocks[0].firstChild!.type.name, result)
    }
  }
})

test('body search opens matching section content but preserves folds in subordinate sections', () => {
  const e = editor(section(key(2), n.collapse.create(null, p('月影')),
    section(key(3), n.collapse.create(null, p('別の本文')))))
  e.toggle('collapse', 1)
  e.toggle('collapse')
  e.toggle('heading')
  revealEditorAnchor(e.view, key(2), true)
  assert.equal(e.expanded('heading'), 'true')
  assert.equal(e.expanded('collapse'), 'true')
  assert.equal(e.expanded('collapse', 1), 'false')
  assert.equal(undoDepth(e.state), 0)
})

test('a search hit in an import opens only the folds enclosing that reference block', () => {
  const reference = n.block_reference.create({ key: key(3), ref: { kind: 'index' } })
  const e = editor(section(key(2), n.collapse.create(null, reference), n.collapse.create(null, p('別の本文'))))
  e.toggle('collapse', 1)
  e.toggle('collapse')
  e.toggle('heading')
  revealEditorAnchor(e.view, key(3), true, 'insertion')
  assert.equal(e.expanded('heading'), 'true')
  assert.equal(e.expanded('collapse'), 'true')
  assert.equal(e.expanded('collapse', 1), 'false')
  assert.equal(undoDepth(e.state), 0)
})
