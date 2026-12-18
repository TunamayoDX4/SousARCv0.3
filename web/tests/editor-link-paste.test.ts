import assert from 'node:assert/strict'
import { setImmediate } from 'node:timers/promises'
import { mock, test, type TestContext } from 'node:test'
import { GapCursor } from 'prosemirror-gapcursor'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { Fragment, Slice, type Node as PMNode } from 'prosemirror-model'
import { TextSelection, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { EditorClipboard, editorClipboardGuard } from '../src/editor/editorClipboard.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { tableAxisActions } from '../src/editor/tableAxis.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'
import type { LinkSource, ResolvedLink } from '../src/reader/linkService.ts'
import type { BlockNode, EditableBody, InlineNode, TableCell, TableCellBlock } from '../src/reader/types.ts'

type Inline = InlineNode<true>
type Block = BlockNode<true>
const external = 'https://outside.test/target'
const previous = 'https://outside.test/previous'
const key = '01a1cdde-1b0b-785f-8e2f-24c05700a1e5'
const anchor = 'AAAAAAAAAAA'
const internal = 'sarcdoc:' + key + '#' + anchor
const origin = 'https://sousarc.test'
const address = origin + '/?read=owner%2Fworkshop%2Fbook%2Fpage#' + anchor
const resolved = { href: internal, label: '文書名' }
const text = (value: string): Inline => ({ type: 'text', key: newKey(), text: value })
const link = (href: string, ...children: Inline[]): Inline => ({ type: 'link', key: newKey(), href, children })
const style = (type: 'strong' | 'italic', ...children: Inline[]): Inline => ({ type, key: newKey(), children })
const paragraph = (...children: Inline[]): Extract<TableCellBlock<true>, { type: 'paragraph' }> => ({ type: 'paragraph', key: newKey(), children })
const code: Block = { type: 'code_block', key: 'BBBBBBBBBBA', language: 'markdown', text: 'コード' }

function fixture(blocks: Block[], resolve?: ConstructorParameters<typeof EditorClipboard>[3]) {
  const original: EditableBody = { schema_version: 9, 'doc-root': { type: 'section', anchor: newKey(),
    heading: { title: 'タイトル', level: 1 }, children: blocks } }
  let state = createEditorState(original)
  let destroyed = false
  const notice = mock.fn<(message: string) => void>()
  const pasteText = mock.fn()
  const pasteHTML = mock.fn()
  const view = {
    get state() { return state },
    get isDestroyed() { return destroyed },
    pasteText, pasteHTML,
    dispatch(tr: Transaction) {
      const before = state
      state = state.apply(tr)
      state.doc.check()
      lifecycle.update?.(view, before)
    },
  } as unknown as EditorView
  const lifecycle = editorClipboardGuard.spec.view!(view)
  const clipboard = new EditorClipboard(view, tableAxisActions, notice, resolve)
  const transform = editorClipboardGuard.props.transformPasted!.bind(editorClipboardGuard)
  const handle = editorClipboardGuard.props.handlePaste!.bind(editorClipboardGuard)

  function at(matches: (node: PMNode) => boolean) {
    let found = -1
    state.doc.descendants((node, pos) => {
      if (found === -1 && matches(node)) found = pos
    })
    assert.ok(found >= 0)
    return found
  }
  function select(from: number, to = from) {
    view.dispatch(state.tr.setSelection(TextSelection.create(state.doc, from, to)))
  }
  function native(raw: string, { plain = false, html = '' } = {}) {
    const preventDefault = mock.fn()
    const event = { type: 'paste', preventDefault, stopImmediatePropagation: mock.fn(),
      clipboardData: { getData: (type: string) => type === 'text/html' ? html : raw },
    } as unknown as ClipboardEvent
    clipboard.handleNative(event)
    if (preventDefault.mock.callCount()) return true
    const slice = new Slice(Fragment.from(schema.text(raw)), 0, 0)
    return handle(view, event, transform(slice, view, plain))
  }
  return {
    original, clipboard, view, notice, pasteText, pasteHTML, at, select, native,
    destroy() { lifecycle.destroy?.(); destroyed = true },
    get state() { return state },
    get body() { return docToBody(state.doc) },
  }
}

function textMarks(doc: PMNode) {
  const pieces: Array<[string, string | null, ...string[]]> = []
  doc.descendants(node => {
    if (node.isText) pieces.push([node.text!, schema.marks.link.isInSet(node.marks)?.attrs.href ?? null,
      ...node.marks.flatMap(mark => ['strong', 'italic'].includes(mark.type.name) ? [mark.type.name] : [])])
  })
  return pieces
}

function checkRoundtrip(body: EditableBody) {
  const keys = new Set<string>()
  function visit(node: { type?: string; anchor?: string; key?: string; children?: unknown[];
    header?: Extract<Block, { type: 'table' }>['header']; body?: Extract<Block, { type: 'table' }>['body']; cols?: unknown[] }) {
    if (node.type === 'dummy') return
    const key = node.anchor ?? node.key ?? node.header?.metadata.key
    assert.ok(key && /^[\w-]{10}[AEIMQUYcgkosw048]$/.test(key) && !keys.has(key), `unique SSDF key: ${key}`)
    keys.add(key)
    const children = (node.children ?? node.body?.rows ?? node.cols ?? [])
    children.forEach(child => visit(child as Parameters<typeof visit>[0]))
  }
  visit(body['doc-root'])
  assert.deepEqual(docToBody(bodyToDoc(body)), body)
}

function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (error: Error) => void
  const promise = new Promise<T>((complete, fail) => { resolve = complete; reject = fail })
  return { promise, resolve, reject }
}

function deferredResolver() {
  const requests: Array<{ source: LinkSource; signal: AbortSignal } & ReturnType<typeof deferred<ResolvedLink>>> = []
  const resolve = (source: LinkSource, signal: AbortSignal) => {
    const result = deferred<ResolvedLink>()
    requests.push({ source, signal, ...result })
    return result.promise
  }
  return { requests, resolve }
}

function clipboardRead(t: TestContext, read: () => Promise<unknown>) {
  Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { read } })
  t.after(() => Reflect.deleteProperty(navigator, 'clipboard'))
}

test('native URL paste retargets a styled selection across paragraphs in one undoable change', async () => {
  const e = fixture([
    paragraph(text('前'), style('strong', link(previous, text('旧リンク'))), text('終端')),
    paragraph(style('italic', text('後半')), text('あと')),
  ])
  e.select(e.at(node => node.text === '旧リンク') + 1, e.at(node => node.text === '後半') + 1)
  const selection = e.state.selection.toJSON()
  assert.equal(e.native(external), true)
  assert.deepEqual(e.body, e.original)
  await setImmediate()
  assert.deepEqual(textMarks(e.state.doc).slice(1), [
    ['前', null], ['旧', previous, 'strong'], ['リンク', external, 'strong'], ['終端', external],
    ['後', external, 'italic'], ['半', null, 'italic'], ['あと', null],
  ])
  assert.deepEqual(e.state.selection.toJSON(), selection)
  assert.equal(undoDepth(e.state), 1)
  const after = e.body
  checkRoundtrip(after)
  assert.ok(undo(e.state, e.view.dispatch))
  assert.deepEqual(e.body, e.original)
  assert.deepEqual(e.state.selection.toJSON(), selection)
  assert.ok(redo(e.state, e.view.dispatch))
  assert.deepEqual(e.body, after)
})

test('pasting on an entire link also retargets any nested links within its selection', async () => {
  const e = fixture([paragraph(link(previous, text('先頭'), link(internal, style('italic', text('末尾')))))])
  const start = e.at(node => node.text === '先頭')
  e.select(start, start + '先頭末尾'.length)
  assert.equal(e.native(external), true)
  await setImmediate()
  assert.deepEqual(textMarks(e.state.doc).slice(1), [['先頭', external], ['末尾', external, 'italic']])
  e.state.doc.descendants(node => {
    assert.ok(node.marks.filter(mark => mark.type === schema.marks.link).length <= 1)
  })
  checkRoundtrip(e.body)
})

test('a block-end cursor inserts a linked paragraph and returns to the gap on undo', async () => {
  const e = fixture([code])
  const end = e.at(node => node.type.name === 'code_block') + e.state.doc.firstChild!.lastChild!.nodeSize
  const cursor = new GapCursor(e.state.doc.resolve(end))
  e.view.dispatch(e.state.tr.setSelection(cursor))
  assert.equal(e.native(external), true)
  await setImmediate()
  const after = e.body['doc-root'].children
  assert.deepEqual(after[0], code)
  assert.equal(after[1].type, 'paragraph')
  assert.deepEqual(textMarks(e.state.doc).at(-1), [external, external])
  assert.ok(e.state.selection instanceof TextSelection && e.state.selection.empty)
  checkRoundtrip(e.body)
  assert.ok(undo(e.state, e.view.dispatch))
  assert.ok(e.state.selection.eq(cursor))
  assert.deepEqual(e.body, e.original)
})

test('menu paste resolves one internal URL and inserts its title inside a styled link without retargeting the neighbors', async t => {
  const { resolve, requests } = deferredResolver()
  const e = fixture([paragraph(style('strong', link(previous, text('旧リンク'))))], resolve)
  Object.assign(globalThis, { location: new URL(origin) })
  t.after(() => Reflect.deleteProperty(globalThis, 'location'))
  clipboardRead(t, async () => [{ types: ['text/plain'], getType: () => new Blob([address]) }])
  e.select(e.at(node => node.text === '旧リンク') + 1)
  e.view.dispatch(e.state.tr.insertText('前'))
  const before = e.body
  await e.clipboard.run('paste')
  assert.equal(requests.length, 1)
  assert.deepEqual(requests[0].source, { kind: 'address', path: 'owner/workshop/book/page', anchor })
  requests[0].resolve(resolved)
  await setImmediate()
  const after = e.body
  assert.equal(e.pasteText.mock.callCount(), 0)
  assert.deepEqual(textMarks(e.state.doc).slice(1), [
    ['旧前', previous, 'strong'], ['文書名', internal, 'strong'], ['リンク', previous, 'strong'],
  ])
  checkRoundtrip(after)
  e.view.dispatch(e.state.tr.insertText('後'))
  assert.equal(undoDepth(e.state), 3)
  for (const expected of [after, before, e.original]) {
    assert.ok(undo(e.state, e.view.dispatch))
    assert.deepEqual(e.body, expected)
  }
})

test('a rectangle pastes links on each complete cell owner and protects empty and partially overlapped cells', async () => {
  const cell = (children: Inline[], colspan = 1): TableCell<true> =>
    ({ type: 'table_cell', key: newKey(), children: [paragraph(...children)], ...(colspan > 1 && { colspan }) })
  const topLeft = cell([style('strong', text('結合'))], 2), topRight = cell([text('右上')])
  const image: TableCellBlock<true> = { type: 'image', key: newKey(), image_key: key,
    viewer_enabled: true, alt: '画像', element_description: '説明' }
  topLeft.children.push(image, paragraph(text('二段落目')), paragraph())
  const bottomLeft = cell([link(previous, text('左下'))]), empty = cell([]), bottomRight = cell([text('右下')])
  const table: Block = { type: 'table', header: { metadata: { key: newKey(), display_name: '表題' }, settings: {} },
    body: { rows: [[topLeft, { type: 'dummy' as const, count: 1 }, topRight], [bottomLeft, empty, bottomRight]].map(cols =>
      ({ type: 'table_row', key: newKey(), cols })) } }
  const e = fixture([table])
  const cellStart = (cell: TableCell<true>) => e.at(node => node.attrs.key === cell.key) + 2
  function selectRectangle(start: TableCell<true>, end: TableCell<true>) {
    const doc = e.state.doc
    const selection = TableRangeSelection.between(doc.resolve(cellStart(start)), doc.resolve(cellStart(end)))
    assert.ok(selection)
    e.view.dispatch(e.state.tr.setSelection(selection))
    return selection
  }
  assert.equal(selectRectangle(topRight, empty).area.rect.partial.length, 1)
  assert.equal(e.native(external), true)
  await setImmediate()
  assert.deepEqual(e.body, e.original)

  const complete = selectRectangle(bottomRight, topLeft)
  const selection = complete.toJSON()
  // A copied rectangle is a table slice. It cannot be fitted as cell content.
  assert.equal(editorClipboardGuard.props.handlePaste!.call(editorClipboardGuard,
    e.view, {} as ClipboardEvent, complete.content()), true)
  assert.deepEqual(e.body, e.original)
  assert.equal(e.native(external), true)
  await setImmediate()
  assert.deepEqual(textMarks(e.state.doc).slice(2), [
    ['結合', external, 'strong'], ['二段落目', external], ['右上', external], ['左下', external], ['右下', external],
  ])
  const saved = e.body['doc-root'].children[0]
  assert.equal(saved.type, 'table')
  assert.deepEqual(saved.body.rows[1].cols[1], empty)
  const savedTop = saved.body.rows[0].cols[0]
  assert.equal(savedTop.type, 'table_cell')
  assert.deepEqual(savedTop.children[1], image)
  assert.deepEqual(savedTop.children[3], topLeft.children[3])
  assert.deepEqual(e.state.selection.toJSON(), selection)
  checkRoundtrip(e.body)
  assert.ok(undo(e.state, e.view.dispatch))
  assert.deepEqual(e.body, e.original)

  e.select(cellStart(empty))
  assert.equal(e.native(external), true)
  await setImmediate()
  assert.deepEqual(textMarks(e.state.doc).find(([label]) => label === external), [external, external])
  checkRoundtrip(e.body)
})

test('native explicit plain, HTML, unsupported blocks and ambiguous text remain on the existing paste path', () => {
  const table: Block = { type: 'table', header: { metadata: { key: newKey(), display_name: '表題' }, settings: {} }, body: { rows: [] } }
  const { resolve, requests } = deferredResolver()
  const e = fixture([paragraph(text('本文')), code, table], resolve)
  for (const type of ['root_heading', 'code_block', 'caption']) {
    e.select(e.at(node => node.type.name === type) + 1)
    assert.equal(e.native(internal), false, type)
  }
  e.select(e.at(node => node.text === '本文'))
  assert.equal(e.native(internal, { plain: true }), false)
  assert.equal(e.native(internal, { html: '<strong>文書名</strong>' }), false)
  for (const raw of [key, 'owner/workshop/book/page', '本文 ' + external, external + '\n' + internal, 'javascript:alert(1)']) {
    assert.equal(e.native(raw), false)
  }
  assert.equal(requests.length, 0)
})

test('the menu selects HTML first and keeps its explicit plain paste path', async t => {
  const { resolve, requests } = deferredResolver()
  const e = fixture([paragraph(text('本文'))], resolve)
  e.select(e.at(node => node.text === '本文'))
  const html = '<strong>文書名</strong>'
  clipboardRead(t, async () => [{ types: ['text/html', 'text/plain'],
    getType: (type: string) => new Blob([type === 'text/html' ? html : internal]) }])
  await e.clipboard.run('paste')
  await e.clipboard.run('paste-plain')
  assert.deepEqual(e.pasteHTML.mock.calls.map(call => call.arguments[0]), [html])
  assert.deepEqual(e.pasteText.mock.calls.map(call => call.arguments[0]), [internal])
  assert.equal(requests.length, 0)
})

test('resolution failure preserves a range and inserts unlinked input at a cursor inside an existing link', async () => {
  for (const collapsed of [true, false]) {
    const { resolve, requests } = deferredResolver()
    const e = fixture([paragraph(style('italic', link(previous, text('旧リンク'))))], resolve)
    const from = e.at(node => node.text === '旧リンク') + 1
    e.select(from, collapsed ? from : from + 1)
    assert.equal(e.native(internal), true)
    requests[0].reject(new Error(collapsed ? 'Missing anchor' : 'HTTP 403'))
    await setImmediate()
    assert.match(e.notice.mock.calls.at(-1)!.arguments[0], /リンク先/)
    if (collapsed) {
      assert.deepEqual(textMarks(e.state.doc).slice(1), [['旧', previous, 'italic'],
        [internal, null, 'italic'], ['リンク', previous, 'italic']])
      checkRoundtrip(e.body)
      assert.ok(undo(e.state, e.view.dispatch))
    }
    assert.deepEqual(e.body, e.original)
  }
})

test('stale responses cannot apply after target changes, cancellation or a newer paste', async () => {
  for (const changed of ['selection', 'document', 'cancel', 'destroy', 'newer link', 'newer plain']) {
    const { resolve, requests } = deferredResolver()
    const e = fixture([paragraph(text('本文'))], resolve)
    const from = e.at(node => node.text === '本文')
    e.select(from)
    assert.equal(e.native(internal), true)
    const first = requests[0]
    switch (changed) {
      case 'selection': e.select(from + 1); e.select(from); break
      case 'document': e.view.dispatch(e.state.tr.insertText('編集')); break
      case 'cancel': e.clipboard.cancel(); break // The inactive tab effect calls cancel().
      case 'destroy': e.destroy(); break
      case 'newer link': assert.equal(e.native(external), true); break
      case 'newer plain': assert.equal(e.native(external, { plain: true }), false); break
    }
    assert.ok(first.signal.aborted, changed)
    const before = e.body
    if (changed === 'newer plain') first.reject(new Error('Network disconnected'))
    else first.resolve(resolved)
    await setImmediate()
    assert.deepEqual(e.body, before, changed)
    assert.equal(e.notice.mock.calls.at(-1)!.arguments[0], '', changed)
    if (changed === 'newer link') {
      requests[1].resolve({ href: external, label: external })
      await setImmediate()
      assert.deepEqual(textMarks(e.state.doc)[1], [external, external])
    }
  }
})

test('a pending menu read cannot overtake a newer native paste', async t => {
  const read = deferred<unknown>()
  clipboardRead(t, () => read.promise)
  const e = fixture([paragraph(text('本文'))])
  e.select(e.at(node => node.text === '本文'))
  const pending = e.clipboard.run('paste')
  assert.equal(e.native(external), true)
  read.resolve([{ types: ['text/plain'], getType: () => new Blob([previous]) }])
  await pending
  await setImmediate()
  assert.deepEqual(textMarks(e.state.doc).slice(1), [[external, external], ['本文', null]])
})
