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
import { upgradeSsdfV9 } from '../src/migration/ssdfV9.ts'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { headingCommand, inlineCommand, insertCode, insertTable, linkCommand, listCommand, markActive, nextCell,
  paragraphCommand, quoteCommand, setTableHeader, tableCommand } from '../src/editor/commands.ts'
import { freshSlice, identityPlugin } from '../src/editor/identity.ts'
import { linkIssue, newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import type { BlockNode, EditableBody, InlineNode, TextInlineNode } from '../src/reader/types.ts'

type Inline = InlineNode<true>
type TextInline = TextInlineNode<true>
type Block = BlockNode<true>
const text = (value: string): TextInline => ({ type: 'text', key: newKey(), text: value })
const styled = (type: 'strong' | 'emphasis' | 'italic' | 'small' | 'strike') =>
  (...children: TextInline[]): TextInline => ({ type, key: newKey(), children })
const strong = styled('strong'), emphasis = styled('emphasis')
const italic = styled('italic'), small = styled('small'), strike = styled('strike')
const para = (...children: Inline[]): Extract<Block, { type: 'paragraph' }> => ({ type: 'paragraph', key: newKey(), children })
const body = (...children: Block[]): EditableBody => ({ schema_version: 9,
  'doc-root': { type: 'section', anchor: newKey(), heading: { level: 1, title: '本文の見出し' }, children } })
const href = 'sarcdoc:01a1cdde-1b0b-7a36-8d65-29143df2e2f1#AAAAAAAAAAA'

function firstParagraph(value: EditableBody) {
  const block = value['doc-root'].children[0]
  assert.ok(block.type === 'paragraph')
  return block
}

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

test('all seven seeded v1 documents round trip as v9 with the keys derived by the SSDF importer', async () => {
  const base = new URL('../../src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/', import.meta.url)
  function load(file: string) { return JSON.parse(readFileSync(new URL(file, base), 'utf8')) }
  interface Entry { book_uuid?: string; page_uuid?: string; body_path: string; child_pages: Entry[] }
  interface SeedNode {
    type: string
    key?: string
    anchor?: string
    caption?: string
    header?: boolean
    children?: SeedNode[]
  }
  let count = 0
  async function check(entry: Entry) {
    const original: { 'doc-root': SeedNode } = load(entry.body_path)
    const uuid = Buffer.from((entry.book_uuid ?? entry.page_uuid)!.replaceAll('-', ''), 'hex')
    const seed = createHash('sha256').update('sousarc-ssdf-node-key-v1\0').update(uuid)
    function assign(node: SeedNode, path: number[]) {
      const bytes = Buffer.alloc(path.length * 8)
      path.forEach((index, i) => bytes.writeBigUInt64BE(BigInt(index), i * 8))
      node[node.type === 'section' || node.type === 'table' ? 'anchor' : 'key'] =
        seed.copy().update(bytes).digest().subarray(0, 8).toString('base64url')
      node.children?.forEach((child, i) => assign(child, [...path, i]))
    }
    assign(original['doc-root'], [])
    // Project the seeded v1 tables into v9, retaining the importer keys of existing nodes.
    function migrateSeed(node: SeedNode): object {
      if (node.type === 'table') {
        assert.ok(node.children)
        return { type: 'table', header: {
          metadata: { key: node.anchor, display_name: node.caption },
          settings: { header_position: 'first_row' },
        }, body: { rows: node.children.map((row, i) => {
          assert.ok(row.children)
          const cols = row.children.map(cell => {
            assert.equal(cell.header, i === 0)
            return { type: 'table_cell', key: cell.key, children: cell.children }
          })
          return { type: 'table_row', key: row.key, cols }
        }) } }
      }
      return node.children ? { ...node, children: node.children.map(migrateSeed) } : node
    }
    const expected = { ...original, schema_version: 9, 'doc-root': migrateSeed(original['doc-root']) }
    const migrated = await upgradeSsdfV9(original)
    assert.deepEqual(migrated, expected)
    unique(migrated)
    const state = createEditorState(migrated)
    state.doc.check()
    assert.deepEqual(docToBody(state.doc), expected)
    count++
    for (const child of entry.child_pages) await check(child)
  }
  await check(load('books/sprite-ideas.json'))
  assert.equal(count, 7)
})

test('no-op retains leaf boundaries, empty wrappers, duplicate mark types, nesting order, links and code', () => {
  const original = body(para(text(''), text('a'), text('b'),
    strong(strong(text('x')), emphasis(), strong(), text('')), strong(text('y')), strong(text('z')),
    emphasis(strong(emphasis(text('a'))), text('b')), { type: 'code', key: newKey(), text: '' },
    { type: 'link', key: newKey(), href: 'bad target', children: [strong(text('修正'))] }),
    { type: 'code_block', key: newKey(), language: 'markdown', text: '\n# 見出し\n' })
  const doc = bodyToDoc(original)
  doc.check()
  assert.deepEqual(docToBody(schema.nodeFromJSON(doc.toJSON())), original)
  assert.equal(docToBody(bodyToDoc(body())).schema_version, 9)
})

test('v9 preserves keyed multiline text and code across reload and unrelated edits', () => {
  const paragraph = para(strong(text('\n左\n\n'), text('\n'), text('右\n'),
    { type: 'code', key: newKey(), text: '\n<&\n\n' }), text(''))
  const original = body(paragraph, para(text('別')))
  const doc = bodyToDoc(original)
  const multiline = doc.child(0).child(1)
  assert.equal(multiline.children.filter(node => node.type === schema.nodes.hard_break).length, 8)
  assert.equal(multiline.textContent, '\n左\n\n\n右\n\n<&\n\n')
  assert.deepEqual(docToBody(schema.nodeFromJSON(doc.toJSON())), original)
  const e = editing(original)
  e.select(e.pos('paragraph', 1) + 1)
  e.type('他')
  assert.deepEqual(e.body['doc-root'].children[0], paragraph)
  assert.equal(e.body.schema_version, 9)
  unique(e.body)
})

test('a soft break inherits its leaf identity, and copying the whole run creates one fresh leaf', () => {
  const leaf = text('一\n二')
  const marked = strong(leaf)
  const original = body(para(marked))
  const e = editing(original)
  const start = e.pos('paragraph') + 1
  e.select(start + 1)
  e.dispatch(e.state.tr.replaceSelectionWith(schema.nodes.hard_break.create()))
  const changed = { ...marked, children: [{ ...leaf, text: '一\n\n二' }] }
  const content = e.doc.nodeAt(start - 1)!.content
  for (const copied of [freshSlice(new Slice(content, 0, 0)).content, content]) {
    e.dispatch(closeHistory(e.state.tr).insert(start, copied))
    const result = e.body['doc-root'].children[0]
    assert.ok(result.type === 'paragraph')
    assert.deepEqual(result.children[1], changed)
    const copy = result.children[0]
    assert.ok(copy.type === 'strong' && copy.children.length === 1)
    assert.ok(copy.children[0].type === 'text' && copy.children[0].text === '一\n\n二')
    unique(e.body)
    e.run(undo)
  }
  e.run(undo)
  assert.deepEqual(e.body, original)
})

test('plain paste inherits destination marks and preserves LF, including blank lines in cells', () => {
  const e = editing(body(para(strong(text('前')))))
  const paste = (value: string) => {
    const view = e as unknown as EditorView
    const props = identityPlugin.props
    const parsed = props.clipboardTextParser!.call(identityPlugin, value, e.state.selection.$from, true, view)
    const copied = props.transformPasted!.call(identityPlugin, parsed, view, true)
    props.handlePaste!.call(identityPlugin, view, {} as ClipboardEvent, copied)
  }
  e.select(e.pos('paragraph') + 2)
  paste('A\r\nB\r\n \t　\r\nC\n')
  const paragraphs = e.body['doc-root'].children
  assert.equal(paragraphs.length, 2)
  for (const [i, block] of paragraphs.entries()) {
    assert.ok(block.type === 'paragraph' && block.children.length === 1)
    const mark = block.children[0]
    assert.ok(mark.type === 'strong')
    assert.deepEqual(mark.children.map(leaf => 'text' in leaf && leaf.text), i ? ['C\n'] : ['前', 'A\nB'])
  }
  unique(e.body)
  e.run(listCommand(false))
  paste('甲\n\n\n乙')
  const list = e.body['doc-root'].children[1]
  assert.ok(list.type === 'list' && list.children.length === 1)
  const item = e.doc.nodeAt(e.pos('list_item'))!
  assert.deepEqual(item.children.map(block => block.textContent), ['C\n甲', '\n乙'])
  e.run(insertTable)
  e.select(e.pos('table_header') + 1)
  e.run(inlineCommand('strong'))
  paste('\r\nA\r\n\r\nB\n')
  const cell = e.doc.nodeAt(e.pos('table_header'))!
  assert.equal(cell.textContent, '\nA\n\nB\n')
  assert.equal(cell.childCount, 6)
  assert.ok(cell.children.every(node => schema.marks.strong.isInSet(node.marks)))
  assert.equal(new Set(cell.children.map(node => schema.marks.text_key.isInSet(node.marks)?.attrs.key)).size, 1)
  unique(e.body)
})

test('v9 retains authored link metadata through document JSON and prose edits', () => {
  for (const metadata of [undefined, {}, { links: [] }, { links: [
    { href, label: '章' }, { href: 'https://sousarc.example/?read=author%2Fbook' },
  ] }]) {
    const original: EditableBody = { ...body(para(text('本文'))),
      ...(metadata !== undefined && { metadata }) }
    const restored = schema.nodeFromJSON(bodyToDoc(original).toJSON())
    assert.deepEqual(docToBody(restored), original)
    const e = editing(original)
    e.select(e.pos('paragraph') + 1)
    e.type('追記')
    assert.equal(e.body.schema_version, 9)
    assert.equal(Object.hasOwn(e.body, 'metadata'), metadata !== undefined)
    assert.deepEqual(e.body.metadata, metadata)
  }
})

test('v9 keeps nested wrapper identities following an earlier code block', () => {
  const code: Block = { type: 'code_block', key: newKey(), language: 'markdown', text: '先' }
  const nested = para(italic(emphasis(small(strike(italic(text('甲'), text('乙'))), strike(), text('')))))
  const quote: Block = { type: 'quote', key: newKey(), children: [nested] }
  const original = body(code, quote)
  const doc = bodyToDoc(original)
  doc.check()
  assert.deepEqual(docToBody(schema.nodeFromJSON(doc.toJSON())), original)
  const plain = body(para(text('本文')))
  assert.deepEqual(editing(plain).body, plain)
})

test('Mod-i, small and strike combine with emphasis and undo restores the keyed v9 body', () => {
  const original = body(para(emphasis(text('本文'))))
  const e = editing(original)
  const start = e.pos('paragraph') + 1
  e.select(start, start + 2)
  const mac = /Mac|iP(hone|[oa]d)/.test(navigator.platform)
  const shortcut = { key: 'i', metaKey: mac, ctrlKey: !mac } as KeyboardEvent
  assert.ok(e.state.plugins.some(plugin => plugin.props.handleKeyDown?.call(plugin, e as unknown as EditorView, shortcut)))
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
  assert.equal(combined.schema_version, 9)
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
  function nestedRun(value: EditableBody) {
    const outer = firstParagraph(value).children[0]
    assert.ok(outer.type === 'emphasis')
    const inner = outer.children[0]
    assert.ok(inner.type === 'strong')
    return inner.children
  }
  const leaf = nestedRun(expected)[0]
  assert.ok(leaf.type === 'text')
  leaf.text = '前中後'
  assert.deepEqual(e.body, expected)
  e.run(inlineCommand('code'))
  e.type('甲')
  e.type('乙')
  const children = nestedRun(e.body)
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
  const inner = firstParagraph(marked).children[0]
  const source = firstParagraph(original).children[0]
  assert.ok(inner.type === 'strong' && source.type === 'strong')
  assert.equal(inner.children[0].key, source.children[0].key)
  assert.deepEqual(inner.children.map((node: Inline) => node.type), ['text', 'emphasis', 'text'])
  unique(marked)
  e.dispatch(closeHistory(e.state.tr).split(pos + 3))
  const split = e.body
  assert.equal(split['doc-root'].children.length, 2)
  assert.equal(firstParagraph(split).key, firstParagraph(marked).key)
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

test('pasting a keyed slice preserves nested styles and allocates keys in both documents', () => {
  const original = body(para(strong(italic(emphasis(small(strike(text('原')))), text('文')))))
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
  assert.equal(elsewhere.body.schema_version, 9)
  const structure = (value: EditableBody) => JSON.stringify(value['doc-root'].children,
    (field, child) => field === 'key' ? undefined : child)
  assert.equal(structure(elsewhere.body), structure(original))
  const inlinePos = e.pos('paragraph') + 1
  e.dispatch(e.state.tr.insert(inlinePos, freshSlice(new Slice(node.content, 0, 0)).content))
  unique(e.body)
})

test('pasting an open list into an empty item preserves its kind, while copied text stays in the destination list', () => {
  const list = (ordered: boolean, ...blocks: Block[]) => ({ type: 'list' as const, key: newKey(), ordered,
    children: blocks.map(block => ({ type: 'list_item' as const, key: newKey(), children: [block] })),
  })
  const source = editing(body(list(true, para(strong(text('ABC'))), para(text('D')))))
  const target = list(false, para(text('前')), para(), para(text('後')))
  const e = editing(body(target))
  const paste = (slice: Slice) => {
    e.select(e.pos('paragraph', 1) + 1)
    const view = e as unknown as EditorView
    const copied = identityPlugin.props.transformPasted!.call(identityPlugin, slice, view, false)
    assert.ok(identityPlugin.props.handlePaste!.call(identityPlugin, view, {} as ClipboardEvent, copied))
  }
  source.select(source.pos('paragraph') + 2, source.pos('paragraph') + 3)
  paste(source.state.selection.content())
  const result = e.doc.child(0).child(1)
  assert.equal(result.type, schema.nodes.bullet_list)
  assert.deepEqual(result.children.map(item => item.textContent), ['前', 'B', '後'])
  assert.equal(result.child(1).child(0).type, schema.nodes.paragraph)
  e.run(undo)

  paste(Slice.maxOpen(Fragment.from(source.doc.child(0).child(1))))
  const pasted = e.body
  const outer = pasted['doc-root'].children[0]
  assert.ok(outer.type === 'list' && !outer.ordered && outer.children.length === 2)
  assert.deepEqual(outer.children[1], target.children[2])
  const nested = outer.children[0].children[1]
  assert.ok(nested.type === 'list' && nested.ordered && nested.children.length === 2)
  const sourceKeys = allKeys(source.body)
  assert.ok(allKeys(nested).every(key => !sourceKeys.includes(key)))
  assert.equal(e.state.selection.$head.parent.textContent, 'D')
  assert.equal(e.state.selection.$head.parentOffset, 1)
  unique(pasted)
  e.type('!')
  e.run(undo)
  assert.deepEqual(e.body, pasted)
  e.run(undo)
  assert.deepEqual(e.body['doc-root'].children, [target])
  e.run(redo)
  assert.deepEqual(e.body, pasted)
  assert.equal(e.state.selection.$head.parent.textContent, 'D')
  assert.equal(e.state.selection.$head.parentOffset, 1)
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

test('links and code keep v9, undo restores the original, and invalid link text stays repairable', () => {
  const original = body(para(text('参照文')))
  const e = editing(original)
  const start = e.pos('paragraph') + 1
  e.select(start, start + 3)
  e.run(linkCommand(href))
  assert.equal(e.body.schema_version, 9)
  assert.equal(linkIssue(href), null)
  assert.equal(linkIssue('https://example.com/p?q=1#abc'), null)
  for (const invalid of ['javascript:alert(0)', 'sarcdoc:broken', href.toUpperCase(), href + '*', 'http://']) assert.ok(linkIssue(invalid))
  const link = firstParagraph(e.body).children[0]
  assert.ok(link.type === 'link')
  e.select(start + 1)
  e.dispatch(closeHistory(e.state.tr))
  e.run(linkCommand('somewhere invalid'))
  const invalid = firstParagraph(e.body).children[0]
  assert.ok(invalid.type === 'link')
  assert.equal(invalid.href, 'somewhere invalid')
  assert.equal(invalid.key, link.key)
  assert.deepEqual(editing(e.body).body, e.body)
  e.run(undo); e.run(undo)
  assert.deepEqual(e.body, original)
  e.run(insertCode)
  assert.equal(e.state.selection.$from.parent.type, schema.nodes.code_block)
  e.type('# Markdown\n\n日本語')
  const code = e.body['doc-root'].children.at(-1)
  assert.ok(code?.type === 'code_block')
  assert.equal(code.language, 'markdown')
  assert.equal(code.text, '# Markdown\n\n日本語')
  assert.equal(e.body.schema_version, 9)
})

test('body H1 edits, section heading conversion, list splitting/lifting and quoting run real transforms', () => {
  const original = body(para(text('一二')))
  const e = editing(original)
  e.select(e.pos('root_heading') + 1)
  e.type('新')
  assert.equal(e.body['doc-root'].heading.title, '新本文の見出し')
  e.select(e.pos('paragraph') + 2)
  e.run(headingCommand(3))
  const section = e.body['doc-root'].children[0]
  assert.ok(section.type === 'section')
  assert.equal(section.heading.level, 3)
  e.run(paragraphCommand)
  e.run(quoteCommand)
  const quote = e.body['doc-root'].children[0]
  assert.equal(quote.type, 'quote')
  e.run(quoteCommand)
  e.run(listCommand(false))
  e.run(splitListItemKeepMarks(schema.nodes.list_item))
  e.run(listCommand(true))
  const list = e.body['doc-root'].children[0]
  assert.ok(list.type === 'list')
  assert.equal(list.ordered, true)
  assert.deepEqual(list.children.map(item => {
    const paragraph = item.children[0]
    assert.ok(paragraph.type === 'paragraph')
    const leaf = paragraph.children[0]
    assert.ok(leaf.type === 'text')
    return leaf.text
  }), ['一', '二'])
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
  assert.equal(e.doc.resolve(paragraph).parent.textContent, '表の外')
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
  const original = e.body['doc-root'].children[0]
  assert.ok(original.type === 'table')
  assert.equal(original.header.settings.header_position, 'first_row')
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
  const updated = e.body['doc-root'].children[0]
  assert.ok(updated.type === 'table')
  assert.equal(updated.header.metadata.display_name, '表の名前')
  assert.equal(updated.header.metadata.key, original.header.metadata.key)
  assert.equal(updated.header.settings.header_position, 'first_column')
  assert.equal(updated.body.rows[0].key, original.body.rows[0].key)
  assert.deepEqual(updated.body.rows[0].cols[0], original.body.rows[0].cols[0])
  assert.equal(updated.body.rows.length, 3)
  assert.ok(updated.body.rows.every(row => row.cols.length === 3))
  unique(e.body)
  assert.deepEqual(editing(e.body).body, e.body)
  e.select(e.pos('table_cell') + 1)
  e.run(tableCommand('col-remove'))
  e.run(tableCommand('row-remove'))
  e.run(tableCommand('caption-remove'))
  const trimmed = e.body['doc-root'].children[0]
  assert.ok(trimmed.type === 'table')
  assert.equal(trimmed.body.rows.length, 2)
  assert.ok(trimmed.body.rows.every(row => row.cols.length === 2))
  assert.ok(!('display_name' in trimmed.header.metadata))
})

test('v9 preserves nested frames, optional titles, annotated text and existing link metadata', () => {
  const annotated: Inline = { type: 'ruby', key: newKey(), reading: 'つきかげ', children: [
    strong(text('月')), { type: 'link', href, key: newKey(), children: [text('影')] },
  ] }
  const original = body({
    type: 'collapse', key: newKey(), default_close: false, children: [{
      type: 'box', key: newKey(), kind: 'important', title: '伝承', children: [
        para({ type: 'text_color', key: newKey(), color: '#3366cc', children: [
          { type: 'background_color', key: newKey(), color: '#fff0aa', children: [annotated] },
        ] }),
      ],
    }],
  })
  original.metadata = { links: [{ href }] }
  assert.deepEqual(docToBody(bodyToDoc(original)), original)
  assert.deepEqual(editing(original).body, original)
  const stripped = body(para(text('本文')))
  assert.deepEqual(docToBody(bodyToDoc(stripped)), stripped)
})

test('a mark inside a v9 table round-trips even after a horizontal rule', () => {
  const initial = body({ type: 'horizontal_rule', key: newKey() }, {
    type: 'table', header: { metadata: { key: newKey() }, settings: {} }, body: { rows: [
      { type: 'table_row', key: newKey(), cols: [{ type: 'table_cell', key: newKey(), children: [text('月影')] }] },
    ] },
  })
  const e = editing(initial)
  const start = e.pos('table_cell') + 1
  e.dispatch(e.state.tr.addMark(start, start + 2, schema.marks.background_color.create({ color: '#fff0aa' })))
  assert.equal(e.body.schema_version, 9)
  const table = e.body['doc-root'].children[1]
  assert.ok(table.type === 'table')
  const cell = table.body.rows[0].cols[0]
  assert.ok(cell.type === 'table_cell')
  const mark = cell.children[0]
  assert.ok(mark.type === 'background_color')
  assert.equal(mark.color, '#fff0aa')
  assert.ok(mark.children[0].type === 'text' && mark.children[0].text === '月影')
  unique(e.body)
  assert.deepEqual(docToBody(bodyToDoc(e.body)), e.body)
  e.run(undo)
  assert.deepEqual(e.body, initial)
})

test('inline image roundtrip and clipboard keep settings, and copies own independent keys', () => {
  const image: Inline = { type: 'inline_image', key: newKey(), image_key: '01234567-89ab-7cde-8fab-0123456789ab',
    viewer_enabled: false, alt: '月', element_description: '月の説明', thumbnail: { width: '32px' } }
  const original = body(para(strong(text('左')), image, strong(text('右'))))
  const e = editing(original)
  assert.deepEqual(e.body, original)
  assert.deepEqual(docToBody(schema.nodeFromJSON(e.doc.toJSON())), original)
  const pos = e.pos('inline_image')
  const node = e.doc.nodeAt(pos)!
  assert.ok(node.isInline && node.isAtom && node.type.spec.selectable)
  assert.equal(node.type.spec.leafText!(node), '月\n月の説明')
  const { key, type, ...settings } = image
  assert.deepEqual(node.type.spec.toDOM!(node), ['span', { 'data-ssdf-image': JSON.stringify(settings) }])
  const copied = freshSlice(new Slice(Fragment.fromArray([node, node]), 0, 0))
  assert.equal(new Set(copied.content.content.map(image => image.attrs.key)).size, 2)
  assert.ok(copied.content.content.every(image => image.attrs.key !== key && image.attrs.image_key === settings.image_key))
  e.dispatch(e.state.tr.insert(pos, node))
  const after = e.body['doc-root'].children[0]
  assert.ok(after.type === 'paragraph')
  const images = after.children.filter(node => node.type === 'inline_image')
  assert.equal(images.length, 2)
  assert.notEqual(images[0].key, key)
  assert.deepEqual(images[1], image)
  unique(e.body)
  e.run(undo)
  assert.deepEqual(e.body, original)
  // A generic mark transaction cannot set inline-image marks or merge text
  // identities across it.
  e.dispatch(e.state.tr.addMark(pos - 1, pos + 2, schema.marks.emphasis.create()))
  assert.equal(e.doc.nodeAt(pos)!.marks.length, 0)
  unique(e.body)
  assert.deepEqual(docToBody(bodyToDoc(e.body)), e.body)
  e.run(undo)
  assert.deepEqual(e.body, original)
  // @ts-expect-error malformed input must also fail at the untyped wire boundary
  assert.throws(() => bodyToDoc(body(para(strong(image)))), /inline images cannot have marks/)
})
