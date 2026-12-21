import assert from 'node:assert/strict'
import { test } from 'node:test'
import { closeHistory, redo, undo, undoDepth } from 'prosemirror-history'
import { NodeSelection, TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody, referencePositions } from '../src/editor/adapter.ts'
import { headingCommand, inlineCommand, linkCommand, tableCommand } from '../src/editor/commands.ts'
import { editorInputPlugin } from '../src/editor/editorInput.ts'
import { freshSlice, identityPlugin } from '../src/editor/identity.ts'
import { applyRuby } from '../src/editor/inlineFormats.ts'
import {
  authorReference, defineExport, newExportId, prepareReference, referenceDestination, removeReference, selectedReference,
  selectionGridProposal, selectionTarget,
} from '../src/editor/referenceActions.ts'
import { clipboardReference } from '../src/editor/referenceSpec.ts'
import { invalidExports, sourceAnchor, targetBlocks, targetIndex } from '../src/editor/referenceTargets.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'
import type { BlockNode, EditableBody, InlineNode, TableNode, TextInlineNode } from '../src/reader/types.ts'
import { selectRange } from '../src/references/rangeTarget.ts'
import type { InlineReferenceNode, Reference, ReferenceTarget } from '../src/references/types.ts'

const document = '01900123-4567-7000-8000-000000000001'
const imported = { kind: 'import', document, export_id: newExportId() } as const
const inline = (): InlineReferenceNode => ({ type: 'inline_reference', key: newKey(), ref: imported })
const text = (text: string): TextInlineNode<true> => ({ type: 'text', text, key: newKey() })
const cell = (...children: InlineNode<true>[]) => ({ type: 'table_cell' as const, key: newKey(), children })
const tableKey = newKey(), parent = newKey()
const retrieved = { kind: 'retrieve', document, target: { kind: 'cell', table: tableKey, key: parent } } as const
const ruby: TextInlineNode<true> = { type: 'ruby', key: newKey(), reading: 'あおば',
  children: [text('青'), { type: 'strong', key: newKey(), children: [text('葉')] }] }

function body(...children: BlockNode<true>[]): EditableBody {
  return { schema_version: 10, 'doc-root': { type: 'section', anchor: newKey(), heading: { level: 1, title: '本' }, children } }
}

function example(children: InlineNode<true>[], inCell = false) {
  return body(inCell ? { type: 'table', header: { metadata: { key: tableKey }, settings: {} },
    body: { rows: [{ type: 'table_row', key: newKey(), cols: [{ type: 'table_cell', key: parent, children }] }] } } :
    { type: 'paragraph', key: parent, children })
}

function position(state: EditorState, key: string) {
  let at = -1
  state.doc.descendants((node, pos) => { if (node.attrs.key === key || node.attrs.anchor === key) at = pos })
  assert.ok(at > 0)
  return at
}

function editor(input: EditableBody) {
  let state = createEditorState(input)
  const dispatch = (tr: Transaction | undefined) => {
    assert.ok(tr)
    state = state.apply(tr)
    state.doc.check()
    assert.ok(bodyToDoc(docToBody(state.doc)).eq(state.doc))
  }
  const view = { get state() { return state }, dispatch, editable: true, composing: false, focus() {} } as EditorView
  const run = (command: Command) => assert.ok(command(state, dispatch))
  return {
    get state() { return state },
    get body() { return docToBody(state.doc) },
    get start() { return position(state, parent) + 1 },
    dispatch, run,
    select(from: number, to = from) {
      dispatch(state.tr.setSelection(TextSelection.create(state.doc, this.start + from, this.start + to)))
    },
    key(key: string) {
      assert.ok(editorInputPlugin.props.handleKeyDown!.call(editorInputPlugin, view, { key } as KeyboardEvent))
    },
    change(tr: Transaction | undefined) {
      assert.ok(tr)
      const before = state.doc
      const depth = undoDepth(state)
      dispatch(closeHistory(tr))
      const after = state.doc
      assert.equal(undoDepth(state), depth + 1)
      run(undo)
      assert.ok(state.doc.eq(before))
      run(redo)
      assert.ok(state.doc.eq(after))
    },
    define(target = selectionTarget(state), id = newExportId()) {
      assert.ok(target)
      this.change(defineExport(state, id, { name: '対象', target }))
      return id
    },
    get selected() {
      const body = this.body
      const target = body.metadata!.exports![0].target
      assert.equal(target.kind, 'range')
      return selectRange(body, target)?.inlines
    },
  }
}

for (const inCell of [false, true]) {
  const place = inCell ? 'cell' : 'paragraph'
  test(place + ' previews a mid-text insertion or replacement with unique keys and mapped exports before committing', () => {
    for (const replace of [false, true]) {
      const e = editor(example([{ type: 'strong', key: newKey(), children: [text('左中右')] }], inCell))
      e.select(0, 3)
      e.define()
      e.select(1, replace ? 2 : 1)
      const before = e.state
      const prepared = prepareReference(before, replace ? retrieved : imported, replace, true)
      assert.ok(prepared)
      const { transaction, body } = prepared
      assert.equal(e.state, before)
      const block = body['doc-root'].children[0]
      const parent = block.type === 'table' ? block.body.rows[0].cols[0] : block
      assert.ok(parent.type === 'table_cell' || parent.type === 'paragraph')
      const [left, atom, right] = parent.children
      assert.equal(left.type, 'strong')
      assert.equal(atom.type, 'inline_reference')
      assert.equal(right.type, 'strong')
      assert.notEqual(left.key, right.key)
      assert.notEqual(left.children[0].key, right.children[0].key)
      const target = body.metadata!.exports![0].target
      assert.equal(target.kind, 'range')
      assert.deepEqual(selectRange(body, target)?.inlines, parent.children)
      e.change(transaction)
      assert.deepEqual(selectedReference(e.state), atom)
      assert.deepEqual(e.selected?.map(n => n.type), ['strong', 'inline_reference', 'strong'])
    }
  })

  test(place + ' editing a reference at an export endpoint retains its key and range until deletion', () => {
    const atom = inline()
    const e = editor({ ...example([text('前'), atom, text('後')], inCell), schema_version: 13 })
    e.select(0, 2)
    e.define()
    e.select(1, 3)
    e.define()
    e.dispatch(e.state.tr.setSelection(NodeSelection.create(e.state.doc, e.start + 1)))
    const original = e.body.metadata!.exports!
    e.change(authorReference(e.state, retrieved, true, true))
    assert.deepEqual(selectedReference(e.state), { ...atom, ref: retrieved })
    assert.deepEqual(e.body.metadata!.exports, original)
    assert.deepEqual(e.selected?.at(-1), { ...atom, ref: retrieved })
    e.change(removeReference(e.state))
    assert.deepEqual(invalidExports(e.body).map(item => item.id), original.map(item => item.id))
  })

  test(place + ' inline references edit as unmarked leaves with stable keys and separate undo events', () => {
    const e = editor(example([{ type: 'strong', key: newKey(), children: [text('左右')] }], inCell))
    e.select(1)
    assert.equal(referenceDestination(e.state, false, true)?.from, e.start + 1)
    assert.equal(referenceDestination(e.state, true, true), undefined)
    e.change(authorReference(e.state, imported, false, true))
    const first = selectedReference(e.state)!
    assert.equal(first.type, 'inline_reference')
    const node = e.state.doc.nodeAt(e.start + 1)!
    assert.ok(node.isInline && node.isAtom && node.isLeaf && !node.marks.length)
    assert.deepEqual([...referencePositions(e.state.doc)], [[first.key, e.start + 1]])
    assert.equal(e.body.schema_version, 13)
    assert.throws(() => bodyToDoc({ ...e.body, schema_version: 12 }), /v13/)
    assert.equal(docToBody(e.state.tr.setDocAttribute('version', 10).doc).schema_version, 13)
    assert.equal(headingCommand(2)(e.state), false)
    assert.equal(inlineCommand('italic')(e.state), false)
    assert.equal(linkCommand('https://example.org')(e.state), false)
    assert.equal(authorReference(e.state, retrieved, true), undefined)
    e.change(authorReference(e.state, retrieved, true, true))
    assert.deepEqual(selectedReference(e.state), { ...first, ref: retrieved })
    e.select(0, 3)
    assert.equal(applyRuby('よみ')(e.state), false)
    e.run(inlineCommand('italic'))
    e.run(linkCommand('https://example.org'))
    assert.equal(e.state.doc.nodeAt(e.start + 1)!.marks.length, 0)
    e.select(1)
    e.key('ArrowRight')
    assert.equal(selectedReference(e.state)?.key, first.key)
    e.key('ArrowRight')
    assert.equal(e.state.selection.from, e.start + 2)
    e.key('Backspace')
    assert.equal(selectedReference(e.state)?.key, first.key)
    e.key('Backspace')
    assert.equal(referencePositions(e.state.doc).size, 0)
    assert.equal(e.body.schema_version, 13)
    e.run(undo)
    assert.equal(selectedReference(e.state)?.key, first.key)
    e.change(removeReference(e.state))
    assert.equal(referencePositions(e.state.doc).size, 0)
  })

  test(place + ' range follows outside and inside edits, new leaf keys, marks and hard breaks', () => {
    const e = editor(example([text('前abcd後')], inCell))
    e.select(5, 1)
    const id = e.define()
    assert.equal(e.body.schema_version, 13)
    assert.throws(() => bodyToDoc({ ...e.body, schema_version: 12 }), /v13/)
    e.change(e.state.tr.insertText('左', e.start + 1).insertText('右', e.start + 6))
    assert.equal(e.selected?.[0].type, 'text')
    assert.deepEqual(e.selected, [{ ...e.selected![0], text: 'abcd' }])
    e.change(e.state.tr.insertText('内', e.start + 4).delete(e.start + 3, e.start + 4))
    assert.deepEqual(e.selected, [{ ...e.selected![0], text: 'a内cd' }])
    e.select(3, 5)
    e.run(inlineCommand('strong'))
    assert.deepEqual(e.selected?.map(n => n.type), ['text', 'strong', 'text'])
    const changed = e.body.metadata!.exports![0]
    assert.equal(changed.id, id)
    assert.equal(changed.target.kind, 'range')
    assert.notEqual(changed.target.start.key, changed.target.end.key)
    e.select(4)
    e.change(authorReference(e.state, imported, false, true))
    assert.deepEqual(e.selected?.map(n => n.type), ['text', 'strong', 'inline_reference', 'strong', 'text'])
    e.change(e.state.tr.insert(e.start + 3, schema.nodes.hard_break.create()))
    assert.ok(JSON.stringify(e.selected).includes('\\n'))
    assert.deepEqual(invalidExports(e.body), [])
    if (inCell) {
      const original = e.selected
      e.run(tableCommand('col-add'))
      assert.deepEqual(e.selected, original)
    }
  })

  test(place + ' lost endpoints stay detached in the draft, undo and repair preserve the export ID', () => {
    for (const [from, to, value] of [[1, 5, 'abcd'], [1, 5, '新しい言葉'], [1, 2, ''], [4, 5, '']] as const) {
      const e = editor(example([text('前abcd後')], inCell))
      e.select(1, 5)
      const id = e.define()
      const original = e.body
      e.change(e.state.tr.insertText(value, e.start + from, e.start + to))
      const broken = e.body
      assert.deepEqual(invalidExports(broken).map(item => item.id), [id])
      assert.equal(e.selected, undefined)
      e.run(undo)
      assert.deepEqual(e.body, original)
      e.run(redo)
      assert.deepEqual(e.body, broken)
      const reopened = editor(broken)
      reopened.change(reopened.state.tr.insertText('追記', reopened.start + 1))
      assert.equal(reopened.selected, undefined)
      reopened.select(1, 3)
      reopened.define(selectionTarget(reopened.state), id)
      assert.deepEqual(invalidExports(reopened.body), [])
      assert.deepEqual(reopened.body.metadata!.exports!.map(item => item.id), [id])
      assert.deepEqual(reopened.selected, [{ ...reopened.selected![0], text: '追記' }])
    }
  })
}

test('inline insertion respects graphemes across empty leaves and CRLF, with a whole ruby as one atom', () => {
  for (const [nodes, at] of [
    [[text('か'), text(''), text('\u3099')], 1],
    [[text('か'), text(''), text('\u3099')], 2],
    [[text('前\r\n後')], 2],
  ] as const) {
    const e = editor(example([...nodes]))
    e.select(at)
    assert.equal(referenceDestination(e.state, false, true), undefined)
    assert.equal(authorReference(e.state, imported, false, true), undefined)
  }
  const e = editor(example([ruby, text('\u3099後')]))
  e.select(2)
  e.change(authorReference(e.state, imported, false, true))
  assert.equal(selectedReference(e.state)?.type, 'inline_reference')
})

test('selection and line use graphemes, whole ruby runs, hard breaks and one slot per authored atom', () => {
  const emoji = '👩🏽‍🚀'
  const leaf = text('行\n' + emoji)
  const image = { type: 'inline_image' as const, key: newKey(), image_key: document,
    alt: '図', viewer_enabled: true, element_description: '' }
  const atom = inline()
  const input = example([text(''), leaf, ruby, image, atom, text('\n終')])
  input.schema_version = 13
  const e = editor(input)
  const start = 3, base = start + emoji.length, end = base + 4
  e.select(start, start + 1)
  assert.equal(selectionTarget(e.state), undefined)
  assert.equal(referenceDestination(e.state, true, true), undefined)
  e.select(base, base + 1)
  assert.equal(selectionTarget(e.state), undefined)
  assert.equal(referenceDestination(e.state, false, true), undefined)
  const line = selectionTarget(e.state, 'line')!
  assert.deepEqual(line, { kind: 'range', parent, start: { key: leaf.key, offset: 2 }, end: { key: atom.key, offset: 1 } })
  e.select(start, end)
  assert.deepEqual(selectionTarget(e.state), line)
  e.define()
  assert.deepEqual(e.selected, [{ ...leaf, text: emoji }, ruby, image, atom])
  assert.deepEqual(targetBlocks(targetIndex(e.body), line), [{ type: 'paragraph', key: parent, children: e.selected }])
  e.change(e.state.tr.insertText('前', e.start + start).insertText('後', e.start + end + 1))
  assert.deepEqual(e.selected, [{ ...leaf, text: emoji }, ruby, image, atom])
  e.change(e.state.tr.delete(e.start + base + 1, e.start + base + 3))
  assert.deepEqual(e.selected, [{ ...leaf, text: emoji }, image, atom])
  e.change(e.state.tr.split(e.start + base + 1))
  assert.equal(invalidExports(e.body).length, 1)
})

test('disappearing parent and combining-mark boundary require reselection even if equal text returns', () => {
  const e = editor(example([text('前か後')]))
  e.select(1, 2)
  e.define()
  e.change(e.state.tr.insertText('\u3099', e.start + 2))
  assert.equal(invalidExports(e.body).length, 1)
  e.run(undo)
  const node = e.state.doc.nodeAt(e.start - 1)!
  e.change(e.state.tr.delete(e.start - 1, e.start - 1 + node.nodeSize))
  assert.equal(invalidExports(e.body).length, 1)
  e.change(e.state.tr.insert(1 + e.state.doc.firstChild!.firstChild!.nodeSize, node))
  assert.equal(invalidExports(e.body).length, 1)
})

test('only valid inline specs can be pasted, keys are reissued and the authoring limit covers duplicate copies', () => {
  const point = { key: newKey(), offset: 0 }
  const range: ReferenceTarget = { kind: 'range', parent, start: point, end: { ...point, offset: 2 } }
  const retrieve: Reference = { kind: 'retrieve', document, target: range, basis: 'a'.repeat(64) }
  const e = editor(example([text('文章')]))
  assert.equal(authorReference(e.state, imported, false, true), undefined)
  e.select(0, 1)
  for (const ref of [imported, retrieved, retrieve]) assert.deepEqual(clipboardReference(JSON.stringify(ref)), { ref })
  for (const ref of [
    { ...imported, title: '取得済み' }, { ...imported, document: 'bad' },
    { ...retrieve, basis: undefined }, { ...retrieve, basis: 'A'.repeat(64) },
    { ...retrieve, target: { ...range, start: { ...point, offset: -1 } } },
    { ...retrieved, basis: 'a'.repeat(64) }, { ...retrieved, target: { kind: 'table', key: tableKey } },
    { kind: 'index' }, { kind: 'snippet', document },
  ] as Reference[]) {
    assert.equal(clipboardReference(JSON.stringify(ref)), false)
    assert.equal(authorReference(e.state, ref, true, true), undefined)
  }
  e.change(authorReference(e.state, retrieve, true, true))
  const original = selectedReference(e.state)!
  const slice = e.state.selection.content()
  const markup = JSON.stringify(schema.nodes.inline_reference.spec.toDOM!(slice.content.firstChild!))
  assert.ok(markup.includes('data-ssdf-reference') && !markup.includes(original.key))
  const copy = freshSlice(slice).content.firstChild!
  assert.deepEqual(copy.attrs.ref, retrieve)
  assert.notEqual(copy.attrs.key, original.key)
  const destination = editor(example([], true))
  destination.select(0)
  const pasted = identityPlugin.props.transformPasted!.call(identityPlugin, slice, { state: destination.state } as EditorView, false)
  destination.change(destination.state.tr.replaceSelection(pasted))
  assert.equal(destination.body.schema_version, 13)
  assert.notEqual([...referencePositions(destination.state.doc).keys()][0], original.key)
  const full = example([inline()])
  full.schema_version = 13
  full['doc-root'].children.push(...Array.from({ length: 511 }, (): BlockNode<true> =>
    ({ type: 'block_reference', key: newKey(), ref: { kind: 'index' } })))
  const limit = editor(full)
  limit.select(0)
  const current = limit.state.doc.nodeAt(limit.start)!
  assert.equal(authorReference(limit.state, imported, false, true), undefined)
  assert.equal(authorReference(limit.state, { kind: 'index' }, false), undefined)
  assert.equal(limit.state.apply(limit.state.tr.insert(limit.start, current)), limit.state)
  assert.equal(limit.state.apply(limit.state.tr.insert(limit.start, copy)), limit.state)
  limit.select(0, 1)
  limit.change(authorReference(limit.state, retrieve, true, true))
  assert.equal(referencePositions(limit.state.doc).size, 512)
  full['doc-root'].children.push({ type: 'paragraph', key: newKey(), children: [inline()] })
  assert.throws(() => bodyToDoc(full), /Too many/)
})

test('row and rectangle proposals require explicit confirmation for partial merged cells', () => {
  const a = cell(text('甲')), b = { ...cell(text('乙')), rowspan: 2 }, c = cell(text('丙'))
  const d = cell(text('丁')), dummy = { type: 'dummy' as const, count: 1 }
  const f = { type: 'function_cell' as const, key: newKey(), formula: { language_version: 1 as const, source: '1' } }
  const rows = [
    { type: 'table_row' as const, key: newKey(), cols: [a, b, c] },
    { type: 'table_row' as const, key: newKey(), cols: [d, dummy, f] },
  ]
  const table: TableNode<true> = { type: 'table', header: { metadata: { key: tableKey }, settings: {} }, body: { rows } }
  const e = editor(body(table))
  const point = (key: string) => e.state.doc.resolve(position(e.state, key) + 1)
  function rectangle(first: string, last: string) {
    const selection = TableRangeSelection.between(point(first), point(last))
    assert.ok(selection)
    e.dispatch(e.state.tr.setSelection(selection))
  }
  e.dispatch(e.state.tr.setSelection(NodeSelection.create(e.state.doc, position(e.state, tableKey))))
  assert.deepEqual(selectionTarget(e.state), { kind: 'table', key: tableKey })
  assert.equal(referenceDestination(e.state, false, true), undefined)
  e.dispatch(e.state.tr.setSelection(NodeSelection.create(e.state.doc, point(f.key).pos)))
  assert.equal(referenceDestination(e.state, false, true), undefined)
  const owner = selectionTarget(e.state)!
  assert.deepEqual(owner, { kind: 'cell', table: tableKey, key: f.key })
  const single = targetBlocks(targetIndex(e.body), owner)?.[0]
  assert.equal(single?.type, 'table')
  assert.deepEqual(single.body.rows[0].cols, [f])
  assert.equal(selectionTarget(e.state, 'row'), undefined)
  const proposal = selectionGridProposal(e.state, 'row')!
  assert.equal(proposal.expanded, true)
  assert.deepEqual(proposal.area, { top: 0, left: 0, bottom: 1, right: 2 })
  assert.deepEqual(proposal.target, { kind: 'row', table: tableKey, keys: rows.map(row => row.key) })
  rectangle(c.key, a.key)
  assert.equal(selectionTarget(e.state), undefined)
  const rect = selectionGridProposal(e.state, 'rect')!
  assert.equal(rect.expanded, true)
  assert.deepEqual(rect.area, proposal.area)
  assert.deepEqual(targetBlocks(targetIndex(e.body), rect.target), [table])
  rectangle(f.key, a.key)
  assert.deepEqual(selectionTarget(e.state), rect.target)
  assert.deepEqual(selectionTarget(e.state, 'row'), proposal.target)
  assert.equal(selectionTarget(e.state, 'cell'), undefined)
  assert.equal(referenceDestination(e.state, true, true), undefined)
  for (const target of [owner, proposal.target, rect.target]) {
    assert.equal(sourceAnchor({ kind: 'retrieve', document, target }), tableKey)
    e.define(target)
    assert.equal(e.body.schema_version, 13)
  }
  assert.deepEqual(invalidExports(e.body), [])
  const draft = e.body
  const changed = draft['doc-root'].children[0]
  assert.equal(changed.type, 'table')
  changed.body.rows[1].key = newKey()
  changed.body.rows[1].cols[2] = cell()
  assert.deepEqual(invalidExports(draft).map(item => item.target.kind), ['cell', 'row', 'rect'])
  const src = editor(body(table))
  const row = proposal.target
  assert.equal(row.kind, 'row')
  for (const ref of [
    { kind: 'retrieve', document, target: rect.target },
    { kind: 'retrieve', document, target: row },
    { kind: 'snippet', document, target: row, mode: 'full' },
  ] as Reference[]) {
    const tr = authorReference(src.state, ref, false)!
    assert.equal(tr.doc.attrs.version, 13)
    assert.throws(() => bodyToDoc({ ...docToBody(tr.doc), schema_version: 12 }), /v13/)
    assert.deepEqual(docToBody(bodyToDoc(docToBody(tr.doc))), docToBody(tr.doc))
  }
  assert.equal(authorReference(src.state, { kind: 'snippet', document, target: row, mode: 'sections' }, false), undefined)
  assert.equal(authorReference(src.state, imported, false)?.doc.attrs.version, 11)
})

test('grouped typing maps several exports independently and leaves other metadata intact', () => {
  const input = example([text('aabbcc')])
  input.metadata = { links: [{ href: 'https://example.org' }] }
  const e = editor(input)
  e.select(0, 2)
  e.define()
  e.select(2, 4)
  e.define()
  e.define({ kind: 'section', key: input['doc-root'].anchor })
  const before = e.body
  e.select(2)
  e.dispatch(closeHistory(e.state.tr.insertText('外')))
  e.dispatch(e.state.tr.insertText('側'))
  const after = e.body
  assert.deepEqual(after.metadata!.links, before.metadata!.links)
  assert.deepEqual(after.metadata!.exports![2], before.metadata!.exports![2])
  for (const [i, item] of after.metadata!.exports!.slice(0, 2).entries()) {
    assert.equal(item.target.kind, 'range')
    assert.equal(item.target.start.offset, i * 4)
    assert.equal(item.target.end.offset, i * 4 + 2)
  }
  e.run(undo)
  assert.deepEqual(e.body, before)
  e.run(redo)
  assert.deepEqual(e.body, after)
})

test('only direct references are accepted and exports can be repaired at the 256-definition limit', () => {
  const bad = example([{ type: 'strong', key: newKey(), children: [inline() as unknown as TextInlineNode<true>] }])
  assert.throws(() => bodyToDoc({ ...bad, schema_version: 13 }), /inline reference/)
  const input = example([text('本文')])
  const target = { kind: 'section', key: input['doc-root'].anchor } as const
  input.schema_version = 11
  const exports = Array.from({ length: 256 }, () => ({ id: newExportId(), name: '節', target }))
  input.metadata = { exports }
  const e = editor(input)
  e.select(0, 2)
  assert.equal(defineExport(e.state, newExportId(), { name: '新規', target }), undefined)
  e.define(selectionTarget(e.state), exports[0].id)
  assert.equal(e.body.schema_version, 13)
  assert.equal(e.body.metadata!.exports!.length, 256)
  assert.equal(e.body.metadata!.exports![0].target.kind, 'range')
  assert.deepEqual(invalidExports(e.body), [])
})
