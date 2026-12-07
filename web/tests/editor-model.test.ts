import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { undo, redo, closeHistory } from 'prosemirror-history'
import { Fragment, Slice } from 'prosemirror-model'
import { splitBlockKeepMarks } from 'prosemirror-commands'
import { splitListItemKeepMarks } from 'prosemirror-schema-list'
import { TextSelection, type Command, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { headingCommand, inlineCommand, insertCode, insertTable, linkCommand, listCommand, markActive, nextCell,
  paragraphCommand, quoteCommand, setTableHeader, tableCommand } from '../src/editor/commands.ts'
import { freshSlice } from '../src/editor/identity.ts'
import { linkIssue, newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import type { BlockNode, EditableBody, InlineNode } from '../src/reader/types.ts'

type Inline = InlineNode<true>
type Block = BlockNode<true>
const text = (value: string): Inline => ({ type: 'text', key: newKey(), text: value })
const styled = (type: 'strong' | 'emphasis' | 'italic' | 'small' | 'strike') =>
  (...children: Inline[]): Inline => ({ type, key: newKey(), children })
const strong = styled('strong'), emphasis = styled('emphasis')
const italic = styled('italic'), small = styled('small'), strike = styled('strike')
const para = (...children: Inline[]): Block => ({ type: 'paragraph', key: newKey(), children })
const body = (...children: Block[]): EditableBody => ({ schema_version: 1,
  'doc-root': { type: 'section', anchor: newKey(), heading: { level: 1, title: '本文の見出し' }, children } })
const href = 'sarcdoc:01a1cdde-1b0b-7a36-8d65-29143df2e2f1#AAAAAAAAAAA'

function editing(initial: EditableBody) {
  let state = createEditorState(initial)
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  return {
    get state() { return state },
    get doc() { return state.doc },
    get body() { return docToBody(state.doc) },
    dispatch,
    run(command: Command) { assert.ok(command(state, dispatch)) },
    select(from: number, to = from) { dispatch(state.tr.setSelection(TextSelection.create(state.doc, from, to))) },
    type(value: string) { dispatch(state.tr.insertText(value)) },
    pos(type: string, nth = 0) {
      let found = -1
      state.doc.descendants((node, pos) => { if (node.type.name === type && nth-- === 0) found = pos })
      assert.notEqual(found, -1, type)
      return found
    },
  }
}

function allKeys(value: unknown, keys: string[] = []): string[] {
  if (value && typeof value === 'object') {
    for (const [field, child] of Object.entries(value)) {
      if (field === 'key' || field === 'anchor') { assert.match(child, /^[\w-]{10}[AEIMQUYcgkosw048]$/); keys.push(child) }
      else allKeys(child, keys)
    }
  }
  return keys
}
function unique(value: unknown) {
  const keys = allKeys(value)
  assert.equal(new Set(keys).size, keys.length)
}

test('all seven seeded v1 documents round trip with the keys derived by the SSDF importer', () => {
  const base = new URL('../../src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/', import.meta.url)
  function load(file: string) { return JSON.parse(readFileSync(new URL(file, base), 'utf8')) }
  interface Entry { book_uuid?: string; page_uuid?: string; body_path: string; child_pages: Entry[] }
  let count = 0
  function check(entry: Entry) {
    const original = load(entry.body_path)
    const uuid = Buffer.from((entry.book_uuid ?? entry.page_uuid)!.replaceAll('-', ''), 'hex')
    const seed = createHash('sha256').update('sousarc-ssdf-node-key-v1\0').update(uuid)
    function assign(node: Record<string, any>, path: number[]) {
      const bytes = Buffer.alloc(path.length * 8)
      path.forEach((index, i) => bytes.writeBigUInt64BE(BigInt(index), i * 8))
      node[node.type === 'section' || node.type === 'table' ? 'anchor' : 'key'] =
        seed.copy().update(bytes).digest().subarray(0, 8).toString('base64url')
      node.children?.forEach((child: Record<string, unknown>, i: number) => assign(child, [...path, i]))
    }
    assign(original['doc-root'], [])
    // The edit snapshot upgrades these seeded v1 tables before the adapter sees them.
    function migrateSeed(node: Record<string, any>) {
      if (node.type === 'table') {
        node.header_position = 'first_row'
        original.schema_version = 4
        node.children.forEach((row: any, i: number) => row.children.forEach((cell: any) => {
          assert.equal(cell.header, i === 0)
          delete cell.header
        }))
      }
      node.children?.forEach(migrateSeed)
    }
    migrateSeed(original['doc-root'])
    const state = createEditorState(original)
    state.doc.check()
    assert.deepEqual(docToBody(state.doc), original)
    count++
    entry.child_pages.forEach(check)
  }
  check(load('books/sprite-ideas.json'))
  assert.equal(count, 7)
})

test('no-op retains leaf boundaries, empty wrappers, duplicate mark types, nesting order and v2 fields', () => {
  const original = body(para(text(''), text('a'), text('b'),
    strong(strong(text('x')), emphasis(), strong(), text('')), strong(text('y')), strong(text('z')),
    emphasis(strong(emphasis(text('a'))), text('b')), { type: 'code', key: newKey(), text: '' },
    { type: 'link', key: newKey(), href: 'bad target', children: [strong(text('修正'))] }),
    { type: 'code_block', key: newKey(), language: 'markdown', text: '\n# 見出し\n' })
  original.schema_version = 2
  const doc = bodyToDoc(original)
  doc.check()
  assert.deepEqual(docToBody(schema.nodeFromJSON(doc.toJSON())), original)
  assert.deepEqual(docToBody(bodyToDoc({ ...body(), schema_version: 2 })).schema_version, 2)
})

test('v5 retains authored link metadata through document JSON and prose edits', () => {
  for (const metadata of [undefined, {}, { links: [] }, { links: [
    { href, label: '章' }, { href: 'https://sousarc.example/?read=author%2Fbook' },
  ] }]) {
    const original: EditableBody = { ...body(para(text('本文'))), schema_version: 5,
      ...(metadata !== undefined && { metadata }) }
    const restored = schema.nodeFromJSON(bodyToDoc(original).toJSON())
    assert.deepEqual(docToBody(restored), original)
    const e = editing(original)
    e.select(e.pos('paragraph') + 1)
    e.type('追記')
    assert.equal(e.body.schema_version, 5)
    assert.equal(Object.hasOwn(e.body, 'metadata'), metadata !== undefined)
    assert.deepEqual(e.body.metadata, metadata)
  }
})

test('v3 keeps nested wrapper identities, and an earlier v2 block does not hide later v3 styles', () => {
  const code: Block = { type: 'code_block', key: newKey(), language: 'markdown', text: '先' }
  const nested = para(italic(emphasis(small(strike(italic(text('甲'), text('乙'))), strike(), text('')))))
  const quote: Block = { type: 'quote', key: newKey(), children: [nested] }
  const original = { ...body(code, quote), schema_version: 3 as const }
  for (const schema_version of [1, 2, 3] as const) {
    const doc = bodyToDoc({ ...original, schema_version })
    doc.check()
    assert.deepEqual(docToBody(schema.nodeFromJSON(doc.toJSON())), original)
  }
  const plainV3 = { ...body(para(text('本文'))), schema_version: 3 as const }
  assert.deepEqual(editing(plainV3).body, plainV3)
})

test('Mod-i, small and strike combine with emphasis and undo restores the keyed v1 body', () => {
  const original = body(para(emphasis(text('本文'))))
  const e = editing(original)
  const start = e.pos('paragraph') + 1
  e.select(start, start + 2)
  const mac = /Mac|iP(hone|[oa]d)/.test(navigator.platform)
  const shortcut = { key: 'i', metaKey: mac, ctrlKey: !mac } as KeyboardEvent
  assert.ok(e.state.plugins.some(plugin => plugin.props.handleKeyDown?.(e as unknown as EditorView, shortcut)))
  const italicized = e.body
  assert.ok(markActive(e.state, 'italic'))
  assert.ok(markActive(e.state, 'emphasis'))
  e.dispatch(closeHistory(e.state.tr))
  e.run(inlineCommand('small'))
  const reduced = e.body
  e.dispatch(closeHistory(e.state.tr))
  e.run(inlineCommand('strike'))
  const combined = e.body
  for (const style of ['emphasis', 'italic', 'small', 'strike'] as const) assert.ok(markActive(e.state, style))
  assert.equal(combined.schema_version, 3)
  const [paragraph] = combined['doc-root'].children
  const [source] = original['doc-root'].children
  assert.ok(paragraph.type === 'paragraph' && source.type === 'paragraph')
  const [emphasisMark] = paragraph.children
  const [originalEmphasis] = source.children
  assert.ok(emphasisMark.type === 'emphasis' && originalEmphasis.type === 'emphasis')
  assert.equal(emphasisMark.key, originalEmphasis.key)
  const [italicMark] = emphasisMark.children
  assert.ok(italicMark.type === 'italic')
  const [smallMark] = italicMark.children
  assert.ok(smallMark.type === 'small')
  const [strikeMark] = smallMark.children
  assert.ok(strikeMark.type === 'strike')
  assert.deepEqual(strikeMark.children, originalEmphasis.children)
  unique(combined)
  e.dispatch(closeHistory(e.state.tr))
  e.run(inlineCommand('italic'))
  assert.ok(!markActive(e.state, 'italic'))
  for (const style of ['emphasis', 'small', 'strike'] as const) assert.ok(markActive(e.state, style))
  e.run(undo); assert.deepEqual(e.body, combined)
  e.run(undo); assert.deepEqual(e.body, reduced)
  e.run(undo); assert.deepEqual(e.body, italicized)
  e.run(undo); assert.deepEqual(e.body, original)
  e.run(redo); assert.deepEqual(e.body, italicized)
})

test('typing in a nested run inherits its marks and keys, including after a cursor toolbar toggle', () => {
  const original = body(para(emphasis(strong(text('前後'))), text('外')))
  const e = editing(original)
  const start = e.pos('paragraph') + 1
  e.select(start + 1)
  e.type('中')
  const expected = structuredClone(original)
  const leaf = ((expected['doc-root'].children[0] as any).children[0].children[0].children[0])
  leaf.text = '前中後'
  assert.deepEqual(e.body, expected)
  e.run(inlineCommand('code'))
  e.type('甲')
  e.type('乙')
  const children = (e.body['doc-root'].children[0] as any).children[0].children[0].children
  assert.deepEqual(children.map((node: Inline) => [node.type, 'text' in node && node.text]),
    [['text', '前中'], ['code', '甲乙'], ['text', '後']])
  assert.equal(children[0].key, leaf.key)
  unique(e.body)
})

test('a partial mark and a paragraph split rekey only split pieces; undo and redo restore their identities', () => {
  const original = body(para(strong(text('abcdef'))))
  const e = editing(original)
  const pos = e.pos('paragraph') + 1
  e.select(pos + 2, pos + 4)
  e.run(inlineCommand('emphasis'))
  const marked = e.body
  const inner = (marked['doc-root'].children[0] as any).children[0]
  assert.equal(inner.children[0].key, (original['doc-root'].children[0] as any).children[0].children[0].key)
  assert.deepEqual(inner.children.map((node: Inline) => node.type), ['text', 'emphasis', 'text'])
  unique(marked)
  e.dispatch(closeHistory(e.state.tr).split(pos + 3))
  const split = e.body
  assert.equal(split['doc-root'].children.length, 2)
  assert.equal((split['doc-root'].children[0] as any).key, (marked['doc-root'].children[0] as any).key)
  unique(split)
  e.run(undo); assert.deepEqual(e.body, marked)
  e.run(undo); assert.deepEqual(e.body, original)
  e.run(redo); e.run(redo); assert.deepEqual(e.body, split)
})

test('Enter at the end of a styled paragraph keeps formatting for typing with fresh SSDF identities', () => {
  const original = body(para(strong(emphasis(text('前')))))
  const e = editing(original)
  e.select(e.pos('paragraph') + 2)
  e.run(splitBlockKeepMarks)
  e.type('あ')
  e.type('と')
  const [before, after] = e.body['doc-root'].children
  assert.deepEqual(before, original['doc-root'].children[0])
  assert.ok(after.type === 'paragraph')
  const outer = after.children[0]
  assert.ok(outer.type === 'strong')
  const inner = outer.children[0]
  assert.ok(inner.type === 'emphasis' && inner.children.length === 1)
  assert.ok(inner.children[0].type === 'text' && inner.children[0].text === 'あと')
  unique(e.body)
})

test('moving a subtree keeps every key; duplicating it before its source claims all-new keys', () => {
  const original = body(para(text('A')), para(emphasis(strong(text('B')))))
  const e = editing(original)
  const a = e.pos('paragraph'), b = e.pos('paragraph', 1)
  const node = e.doc.nodeAt(b)!
  e.dispatch(e.state.tr.delete(b, b + node.nodeSize).insert(a, node))
  assert.deepEqual(e.body['doc-root'].children, [...original['doc-root'].children].reverse())
  e.dispatch(closeHistory(e.state.tr).insert(a, e.doc.nodeAt(a)!))
  const [duplicate, source] = e.body['doc-root'].children
  assert.deepEqual(source, original['doc-root'].children[1])
  assert.ok(allKeys(duplicate).every(key => !allKeys(source).includes(key)))
  unique(e.body)
  e.run(undo); e.run(undo)
  assert.deepEqual(e.body, original)
})

test('pasting a keyed slice preserves nested v3 styles and allocates keys in both documents', () => {
  const original = { ...body(para(strong(italic(emphasis(small(strike(text('原')))), text('文'))))), schema_version: 3 as const }
  const e = editing(original)
  const pos = e.pos('paragraph'), node = e.doc.nodeAt(pos)!
  const slice = new Slice(Fragment.from(node), 0, 0)
  e.dispatch(e.state.tr.replace(pos, pos, freshSlice(slice)).setMeta('paste', true))
  assert.deepEqual(e.body['doc-root'].children[1], original['doc-root'].children[0])
  unique(e.body)
  const elsewhere = editing(body(para()))
  elsewhere.select(elsewhere.pos('paragraph') + 1)
  elsewhere.dispatch(elsewhere.state.tr.replaceSelection(freshSlice(new Slice(node.content, 0, 0))))
  assert.ok(allKeys(elsewhere.body).every(key => !allKeys(original).includes(key)))
  assert.equal(elsewhere.body.schema_version, 3)
  const structure = (value: EditableBody) => JSON.stringify(value['doc-root'].children,
    (field, child) => field === 'key' ? undefined : child)
  assert.equal(structure(elsewhere.body), structure(original))
  const inlinePos = e.pos('paragraph') + 1
  e.dispatch(e.state.tr.insert(inlinePos, freshSlice(new Slice(node.content, 0, 0)).content))
  unique(e.body)
})

test('inserting the same inline nodes directly next to their source keeps two independently keyed runs', () => {
  const original = body(para(strong(text('a'), text('b'))))
  const e = editing(original)
  const p = e.pos('paragraph'), content = e.doc.nodeAt(p)!.content
  e.dispatch(e.state.tr.insert(p + 1, content))
  const paragraph = e.body['doc-root'].children[0]
  assert.ok(paragraph.type === 'paragraph' && paragraph.children.length === 2)
  assert.deepEqual(paragraph.children[1], (original['doc-root'].children[0] as typeof paragraph).children[0])
  unique(e.body)
  const copied = e.body
  e.run(undo); assert.deepEqual(e.body, original)
  e.run(redo); assert.deepEqual(e.body, copied)
})

test('links and code upgrade v1, undo returns to v1 and invalid link text stays repairable', () => {
  const original = body(para(text('参照文')))
  const e = editing(original)
  const start = e.pos('paragraph') + 1
  e.select(start, start + 3)
  e.run(linkCommand(href))
  assert.equal(e.body.schema_version, 2)
  assert.equal(linkIssue(href), null)
  assert.equal(linkIssue('https://example.com/p?q=1#abc'), null)
  for (const invalid of ['javascript:alert(0)', 'sarcdoc:broken', href.toUpperCase(), href + '*', 'http://']) assert.ok(linkIssue(invalid))
  const key = (e.body['doc-root'].children[0] as any).children[0].key
  e.select(start + 1)
  e.dispatch(closeHistory(e.state.tr))
  e.run(linkCommand('somewhere invalid'))
  const invalid = (e.body['doc-root'].children[0] as any).children[0]
  assert.equal(invalid.href, 'somewhere invalid')
  assert.equal(invalid.key, key)
  assert.deepEqual(editing(e.body).body, e.body)
  e.run(undo); e.run(undo)
  assert.deepEqual(e.body, original)
  e.run(insertCode)
  assert.equal(e.state.selection.$from.parent.type, schema.nodes.code_block)
  e.type('# Markdown\n\n日本語')
  const code = e.body['doc-root'].children.at(-1) as any
  assert.equal(code.language, 'markdown')
  assert.equal(code.text, '# Markdown\n\n日本語')
  assert.equal(e.body.schema_version, 2)
})

test('body H1 edits, section heading conversion, list splitting/lifting and quoting run real transforms', () => {
  const original = body(para(text('一二')))
  const e = editing(original)
  e.select(e.pos('root_heading') + 1)
  e.type('新')
  assert.equal(e.body['doc-root'].heading.title, '新本文の見出し')
  e.select(e.pos('paragraph') + 2)
  e.run(headingCommand(3))
  assert.equal((e.body['doc-root'].children[0] as any).heading.level, 3)
  e.run(paragraphCommand)
  e.run(quoteCommand)
  assert.equal(e.body['doc-root'].children[0].type, 'quote')
  e.run(quoteCommand)
  e.run(listCommand(false))
  e.run(splitListItemKeepMarks(schema.nodes.list_item))
  e.run(listCommand(true))
  const list = e.body['doc-root'].children[0] as any
  assert.equal(list.ordered, true)
  assert.deepEqual(list.children.map((item: any) => item.children[0].children[0].text), ['一', '二'])
  unique(e.body)
  e.run(listCommand(true))
  assert.equal(e.body['doc-root'].children.at(-1)?.type, 'paragraph')
})

test('a selection spanning a cell and the following paragraph disables table commands', () => {
  const e = editing(body(para(), para(text('表の外'))))
  e.select(e.pos('paragraph') + 1)
  e.run(insertTable)
  const cell = e.pos('table_cell') + 1
  const paragraph = e.pos('paragraph') + 1
  e.select(cell, paragraph)
  assert.equal(tableCommand('row-remove')(e.state), false)
  e.select(paragraph, cell)
  assert.equal(tableCommand('row-add')(e.state), false)
})

test('table editing keeps caption, row and cell keys, and recomputes header groups and scope', () => {
  const e = editing(body(para()))
  e.select(e.pos('paragraph') + 1)
  e.run(insertTable)
  e.type('見出し')
  const original = e.body['doc-root'].children[0] as any
  assert.equal(original.header_position, 'first_row')
  assert.equal(e.doc.nodeAt(e.pos('table_head'))?.child(0).child(0).attrs.scope, 'col')
  e.run(tableCommand('col-add'))
  e.run(tableCommand('row-add'))
  e.run(setTableHeader('first_column'))
  e.select(e.pos('table_header', 1) + 1)
  assert.equal(e.state.selection.$from.parent.attrs.scope, 'row')
  e.run(nextCell(-1))
  e.run(tableCommand('caption'))
  assert.equal(e.state.selection.$from.parent.type, schema.nodes.caption)
  e.type('表の名前')
  const updated = e.body['doc-root'].children[0] as any
  assert.equal(updated.caption, '表の名前')
  assert.equal(updated.anchor, original.anchor)
  assert.equal(updated.children[0].key, original.children[0].key)
  assert.equal(updated.children[0].children[0].key, original.children[0].children[0].key)
  assert.deepEqual(updated.children[0].children[0].children, original.children[0].children[0].children)
  assert.equal(updated.children.length, 3)
  assert.ok(updated.children.every((r: any) => r.children.length === 3))
  unique(e.body)
  assert.deepEqual(editing(e.body).body, e.body)
  e.select(e.pos('table_cell') + 1)
  e.run(tableCommand('col-remove'))
  e.run(tableCommand('row-remove'))
  e.run(tableCommand('caption-remove'))
  const trimmed = e.body['doc-root'].children[0] as any
  assert.equal(trimmed.children.length, 2)
  assert.ok(trimmed.children.every((r: any) => r.children.length === 2))
  assert.ok(!('caption' in trimmed))
})
