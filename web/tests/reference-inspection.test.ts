import assert from 'node:assert/strict'
import { test, type TestContext } from 'node:test'
import { undo, undoDepth } from 'prosemirror-history'
import type { EditorView } from 'prosemirror-view'
import { docToBody } from '../src/editor/adapter.ts'
import { linkCommand } from '../src/editor/commands.ts'
import { applyPickedLink } from '../src/editor/editorLinkPaste.ts'
import type { EditorState, Transaction } from 'prosemirror-state'
import { functionTarget } from '../src/editor/functionCells.ts'
import { selectedReference } from '../src/editor/referenceActions.ts'
import { inspectionPosition, selectInspectionAnchor } from '../src/editor/editorAnchors.ts'
import { newKey } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { ReaderHttpError } from '../src/reader/http.ts'
import { initialTabs, openInspectionTab, updateTab } from '../src/reader/tabs.ts'
import type { DocumentHeader, EditableBody, EditorTarget, Entry } from '../src/reader/types.ts'
import { confirmInspectionLocation, formulaLocation, referenceUsages, referenceExports, exportOptions,
  type HealthItem, type HealthPage, type InspectionLocation, type UsagePage } from '../src/references/inspection.ts'

const document = '01900123-4567-7000-8000-000000000001'
const book = '01900123-4567-7000-8000-000000000002'
const export_id = '01900123-4567-7000-8000-000000000003'
const entry: Entry = { key: document, title: '利用側', kind: 'page', parent: book, workshop: 'ws', id: 'page', scope: null }
const header: DocumentHeader = { entry, breadcrumbs: [], tags: [], can_create_child_page: false, can_update_document: true, summary: null }
const anchor = newKey()
const location: InspectionLocation = { document, title: entry.title, revision: '2', key: newKey(), anchor, kind: 'import' }
const usage: UsagePage = { document: book, version: 'first', offset: 0, limit: 50, total: 1, documents: 1,
  imports: 1, retrieves: 0, exports: [{ export_id, documents: 1, total: 1 }],
  items: [{ ...location, kind: 'import', document_total: 1, export_id }] }
const signal = new AbortController().signal

test('inspection navigation checks the header, then the exact row at the inspected revision', async () => {
  const order: string[] = []
  const resolveHeader = async () => { order.push('header'); return header }
  const recheck = async () => { order.push('page'); return usage }
  assert.deepEqual(await confirmInspectionLocation(location, true, resolveHeader, recheck, signal), entry)
  assert.deepEqual(order, ['header', 'page'])
  await assert.rejects(() => confirmInspectionLocation({ ...location, revision: '1' }, false, resolveHeader, recheck, signal),
    (error: unknown) => error instanceof ReaderHttpError && error.status === 409)
  await assert.rejects(() => confirmInspectionLocation({ ...location, key: newKey() }, false, resolveHeader, recheck, signal),
    (error: unknown) => error instanceof ReaderHttpError && error.status === 409)
  await assert.rejects(() => confirmInspectionLocation(location, true, async () => ({ ...header, can_update_document: false }),
    async () => { assert.fail('Denied edit must not navigate') }, signal),
  (error: unknown) => error instanceof ReaderHttpError && error.status === 403)
  await assert.rejects(() => confirmInspectionLocation(location, false, resolveHeader,
    async () => { throw new ReaderHttpError(404) }, signal),
  (error: unknown) => error instanceof ReaderHttpError && error.status === 404)
})

test('the original formula can be opened separately from the reference using it', async () => {
  const issue: HealthItem = { ...location, kind: 'import', category: 'formula', issue: 'formula', message: '計算エラー',
    source: { document: book, title: '元の式', revision: '5', anchor: newKey(), cell: newKey() } }
  const health: HealthPage = { book, documents: 2, unchecked: 0, total: 1, offset: 0, limit: 50, version: 'checked', items: [issue] }
  const source = formulaLocation(issue)!
  assert.equal(source.kind, 'formula')
  assert.equal(source.key, issue.source?.cell)
  const sourceEntry = { ...entry, key: book }
  assert.deepEqual(await confirmInspectionLocation(source, true, async () => ({ ...header, entry: sourceEntry }),
    async () => health, signal), sourceEntry)
  await assert.rejects(() => confirmInspectionLocation({ ...source, revision: '4' }, true,
    async () => ({ ...header, entry: sourceEntry }), async () => health, signal),
  (error: unknown) => error instanceof ReaderHttpError && error.status === 409)
})

test('usage pagination sends its snapshot version, exact filter and query credentials', async t => {
  const nextPage = { ...usage, offset: 1, total: 2 }
  const query = { document: book, offset: 1, limit: 50, version: 'first', kind: 'import' as const, export_id }
  const fetch = t.mock.method(globalThis, 'fetch', async (url: RequestInfo | URL, init?: RequestInit) => {
    assert.equal(url, '/api/v1/reference-usages')
    assert.equal(init?.method, 'QUERY')
    assert.equal(init?.credentials, 'same-origin')
    assert.equal(init?.cache, 'no-store')
    assert.equal(new Headers(init?.headers).get('X-SousARC-CSRF'), '1')
    assert.deepEqual(JSON.parse(String(init?.body)), query)
    return new Response(JSON.stringify(nextPage), { headers: { 'Content-Type': 'application/json' } })
  })
  assert.deepEqual(await referenceUsages(query, signal), nextPage)
  fetch.mock.mockImplementation(() => Promise.resolve(new Response(null, { status: 409 })))
  await assert.rejects(() => referenceUsages(query, signal), (error: unknown) => error instanceof ReaderHttpError && error.status === 409)
  fetch.mock.mockImplementation(() => Promise.resolve(new Response(JSON.stringify({ ...nextPage, version: 'different' }),
    { headers: { 'Content-Type': 'application/json' } })))
  await assert.rejects(() => referenceUsages(query, signal), /版が変わりました/)
})

test('inspection navigation preserves the launch tab and reuses an existing editor only for edit', () => {
  const source = updateTab(initialTabs(), 1, { selection: { key: book }, workshop: 'ws' })
  const editor: EditorTarget = { mode: 'update', sessionId: 'session', entry }
  const editing = openInspectionTab(source, 1, entry, location, editor)
  assert.equal(editing.tabs.length, 2)
  assert.deepEqual(editing.tabs[0], source.tabs[0])
  assert.equal(editing.tabs[1].editor, editor)
  assert.deepEqual(editing.tabs[1].anchorRequest, {
    anchor, inspection: { key: location.key, revision: location.revision, kind: location.kind },
  })
  const reading = openInspectionTab(editing, 1, entry, location)
  assert.equal(reading.tabs.length, 3)
  assert.equal(reading.tabs[2].editor, undefined)
  const again = openInspectionTab(reading, 1, entry, { ...location, key: newKey() },
    { ...editor, sessionId: 'other' })
  assert.equal(again.tabs.length, 3)
  assert.equal(again.active, editing.active)
  assert.equal(again.tabs[1].editor, editor)
})

function inspectionView(t: TestContext, state: () => EditorState, dispatch: (tr: Transaction) => void, text = false) {
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'HTMLElement')
  class Element {
    isConnected = true
    getClientRects() { return [1] }
    scrollIntoView() {}
  }
  Object.defineProperty(globalThis, 'HTMLElement', { value: Element, configurable: true })
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, 'HTMLElement', previous)
    else Reflect.deleteProperty(globalThis, 'HTMLElement')
  })
  return {
    get state() { return state() },
    dom: new Element(),
    nodeDOM: () => text ? { parentElement: new Element() } : new Element(),
    dispatch,
    focus() {},
  } as unknown as EditorView
}

test('exact editor positions distinguish block references, inline references and formula cells', t => {
  const inline = newKey()
  const cell = newKey()
  const ref = { kind: 'import', document: book, export_id } as const
  const rootAnchor = newKey()
  const body: EditableBody = { schema_version: 13, 'doc-root': { type: 'section', anchor: rootAnchor,
    heading: { level: 1, title: '本' }, children: [
      { type: 'section', anchor, heading: { level: 2, title: '節' }, children: [
        { type: 'collapse', key: newKey(), default_close: true, children: [
          { type: 'block_reference', key: location.key, ref },
          { type: 'paragraph', key: newKey(), children: [{ type: 'inline_reference', key: inline, ref }] },
          { type: 'table', header: { metadata: { key: newKey() }, settings: {} }, body: {
            rows: [{ type: 'table_row', key: newKey(), cols: [{ type: 'function_cell', key: cell, formula: { language_version: 2, source: '1' } }] }],
          } },
        ] },
      ] },
    ],
  } }
  let state = createEditorState(body)
  const view = inspectionView(t, () => state, tr => { state = state.apply(tr) })
  for (const [key, kind, type] of [
    [location.key, 'import', 'block_reference'], [inline, 'import', 'inline_reference'], [cell, 'formula', 'function_cell'],
  ] as const) {
    const target = { key, kind, revision: '2' }
    const position = inspectionPosition(state, anchor, target)
    assert.notEqual(position, undefined)
    assert.equal(state.doc.nodeAt(position!)?.type.name, type)
    assert.equal(inspectionPosition(state, rootAnchor, target), undefined)
    assert.equal(inspectionPosition(state, anchor, { ...target, kind: 'retrieve' }), undefined)
    assert.equal(selectInspectionAnchor(view, anchor, target), 'scrolled')
    if (kind === 'formula') assert.equal(functionTarget(state)?.cell.attrs.key, key)
    else assert.equal(selectedReference(state)?.key, key)
  }
})

test('a link inspection selects one complete mark across styled runs even beside an identical target', t => {
  const href = 'sarcdoc:' + book + '#' + newKey()
  const first = newKey(), second = newKey()
  const text = (text: string) => ({ type: 'text' as const, key: newKey(), text })
  const body: EditableBody = { schema_version: 13, 'doc-root': { type: 'section', anchor,
    heading: { level: 1, title: '本' }, children: [
      { type: 'paragraph', key: newKey(), children: [
        text('前😀 '),
        { type: 'link', key: first, href, children: [text('一')] },
        { type: 'link', key: second, href, children: [
          { type: 'strong', key: newKey(), children: [text('二😀')] }, text('番目'),
        ] },
      ] },
    ],
  } }
  let state = createEditorState(body)
  const view = inspectionView(t, () => state, tr => { state = state.apply(tr) }, true)
  const target = { key: second, kind: 'link', revision: '2' } as const
  assert.equal(selectInspectionAnchor(view, newKey(), target), 'missing')
  assert.equal(selectInspectionAnchor(view, anchor, { ...target, key: newKey() }), 'missing')
  assert.equal(selectInspectionAnchor(view, anchor, target), 'scrolled')
  assert.equal(state.doc.textBetween(state.selection.from, state.selection.to), '二😀番目')
  const replacement = 'sarcdoc:' + book
  assert.equal(linkCommand(replacement)(state, view.dispatch), true)
  const expected = structuredClone(body)
  const paragraph = expected['doc-root'].children[0]
  assert.ok(paragraph.type === 'paragraph' && paragraph.children[2].type === 'link')
  paragraph.children[2].href = replacement
  assert.deepEqual(docToBody(state.doc)['doc-root'], expected['doc-root'])
  assert.equal(selectInspectionAnchor(view, anchor, { ...target, key: first }), 'scrolled')
  assert.equal(state.doc.textBetween(state.selection.from, state.selection.to), '一')
})

test('link inspection handles empty labels and nested formatting in a table without editing its neighbours', t => {
  const href = 'sarcdoc:' + book
  const empty = newKey(), nested = newKey()
  const body: EditableBody = { schema_version: 10, 'doc-root': { type: 'section', anchor,
    heading: { level: 1, title: '本' }, children: [
      { type: 'table', header: { metadata: { key: newKey() }, settings: {} }, body: {
        rows: [{ type: 'table_row', key: newKey(), cols: [{ type: 'table_cell', key: newKey(), children: [
          { type: 'link', key: empty, href, children: [] },
          { type: 'strong', key: newKey(), children: [
            { type: 'link', key: nested, href, children: [{ type: 'text', key: newKey(), text: '内\n部' }] },
          ] },
        ] }] }],
      } },
    ],
  } }
  let state = createEditorState(body)
  const view = inspectionView(t, () => state, tr => { state = state.apply(tr) })
  const target = { kind: 'link', revision: '2' } as const
  assert.equal(selectInspectionAnchor(view, anchor, { ...target, key: empty }), 'scrolled')
  assert.equal(linkCommand('sarcdoc:' + document)(state, view.dispatch), true)
  assert.equal(selectInspectionAnchor(view, anchor, { ...target, key: nested }), 'scrolled')
  assert.equal(state.doc.textBetween(state.selection.from, state.selection.to), '内\n部')
  assert.equal(linkCommand(null)(state, view.dispatch), true)
  const table = docToBody(state.doc)['doc-root'].children[0]
  assert.ok(table.type === 'table')
  const cell = table.body.rows[0].cols[0]
  assert.ok(cell.type === 'table_cell')
  assert.deepEqual(cell.children[0], { type: 'link', key: empty, href: 'sarcdoc:' + document, children: [] })
  assert.ok(cell.children[1].type === 'strong' && cell.children[1].children[0].type === 'text')
})

test('repair in an existing draft preserves unsaved edits and never falls back to an identical neighbour', t => {
  const href = 'sarcdoc:' + book + '#' + newKey()
  const target = { key: newKey(), revision: '2', kind: 'link' } as const
  const text = (text: string) => ({ type: 'text' as const, key: newKey(), text })
  const body: EditableBody = { schema_version: 10, 'doc-root': { type: 'section', anchor,
    heading: { level: 1, title: '本' }, children: [
      { type: 'paragraph', key: newKey(), children: [
        text('前文'), { type: 'link', key: newKey(), href, children: [text('同じ')] },
        { type: 'link', key: target.key, href, children: [
          text('同'), { type: 'strong', key: newKey(), children: [text('じ')] },
        ] },
      ] },
    ],
  } }
  let state = createEditorState(body)
  const view = inspectionView(t, () => state, tr => { state = state.apply(tr) }, true)
  const before = inspectionPosition(state, anchor, target)!
  const draftText = '下書き'
  view.dispatch(state.tr.insertText(draftText, before - '同じ'.length - 1))
  const dirty = state.doc
  assert.equal(selectInspectionAnchor(view, anchor, target), 'scrolled')
  assert.equal(state.doc, dirty)
  assert.equal(state.selection.from, before + draftText.length)
  assert.equal(undoDepth(state), 1)
  const next = 'sarcdoc:' + document
  assert.ok(applyPickedLink(view, { href: next, label: '別の題名' }))
  const expected = docToBody(dirty)
  const paragraph = expected['doc-root'].children[0]
  assert.ok(paragraph.type === 'paragraph' && paragraph.children[2].type === 'link')
  paragraph.children[2].href = next
  assert.deepEqual(docToBody(state.doc), expected)
  assert.ok(undo(state, view.dispatch))
  assert.ok(state.doc.eq(dirty))
  assert.ok(linkCommand('https://example.test/')(state, view.dispatch))
  const retargeted = state
  assert.equal(selectInspectionAnchor(view, anchor, target), 'missing')
  assert.equal(state, retargeted)
})

test('usage rows and candidate pages bind independent windows to the same saved version', async t => {
  const after = book
  const query = { document: book, version: usage.version, after, search: '000', limit: 1 }
  const candidates = { ...query, more: true, definitions: { [document]: '未使用' }, exports: usage.exports }
  const fetch = t.mock.method(globalThis, 'fetch', async (url: RequestInfo | URL, init?: RequestInit) => {
    assert.equal(url, '/api/v1/reference-usages')
    assert.deepEqual(JSON.parse(String(init?.body)), { ...query, view: 'exports' })
    return Response.json(candidates)
  })
  assert.deepEqual(await referenceExports(query, signal), candidates)
  for (const invalid of [{ version: 'second' }, { after: document }, { search: '別' }, { exports: [] },
    { exports: [{ export_id: after, total: 1, documents: 1 }] }, { exports: [...usage.exports!, ...usage.exports!] }]) {
    fetch.mock.mockImplementation(async () => Response.json({ ...candidates, ...invalid }))
    await assert.rejects(() => referenceExports(query, signal))
  }
  fetch.mock.mockImplementation(async () => new Response(null, { status: 409 }))
  await assert.rejects(() => referenceExports(query, signal), (error: unknown) => error instanceof ReaderHttpError && error.status === 409)
})

test('both inspection windows reject oversized JSON before opening anything', async t => {
  t.mock.method(globalThis, 'fetch', async () => new Response(' '.repeat(4 * 1024 * 1024 + 1), {
    headers: { 'Content-Type': 'application/json' },
  }))
  const request = { document: book, version: usage.version }
  await assert.rejects(() => referenceUsages(request, signal), RangeError)
  await assert.rejects(() => referenceExports(request, signal), RangeError)
})

test('candidate options distinguish equal labels, unused definitions and a selected detached ID from another page', () => {
  const candidates = { document: book, version: usage.version, search: '', limit: 2, more: true,
    definitions: { [document]: '同名', [book]: '同名' },
    exports: [{ export_id: document, total: 0, documents: 0 }, { export_id: book, total: 2, documents: 1 }] }
  assert.deepEqual(exportOptions(candidates, export_id, 7), [
    { id: document, count: 0, name: '同名' }, { id: book, count: 2, name: '同名' }, { id: export_id, count: 7, name: undefined },
  ])
  assert.equal(exportOptions(candidates, book, 2).length, 2)
})

test('display shortening and row order never choose an adjacent insertion', async () => {
  const selected = { ...location, title: '文'.repeat(256) + '…' }
  const other = { ...usage.items[0], key: newKey(), title: selected.title }
  const recheck = async () => ({ ...usage, items: [other, usage.items[0]], total: 2 })
  const saved = { ...entry, title: '文'.repeat(139731) }
  assert.equal(await confirmInspectionLocation(selected, false, async () => ({ ...header, entry: saved }), recheck, signal), saved)
  await assert.rejects(() => confirmInspectionLocation(selected, false, async () => header,
    async () => ({ ...usage, items: [other] }), signal), (error: unknown) => error instanceof ReaderHttpError && error.status === 409)
})

test('a 54,784-ID catalog can open the last detached ID without reading all totals into a location page', async t => {
  const count = 107 * 512
  const id = (n: number) => '01900123-4567-7000-8000-' + n.toString(16).padStart(12, '0')
  const row = (n: number) => ({ export_id: id(n), documents: 1, total: 1 })
  const last = row(count - 1)
  const selected = { ...usage.items[0], kind: 'import', export_id: last.export_id } as const
  const legacy = { ...usage, limit: 1, total: count, documents: 107, imports: count, items: [selected],
    exports: Array.from({ length: count }, (_, n) => row(n)) }
  const locations = { ...legacy, exports: undefined }
  t.mock.method(globalThis, 'fetch', async (_url: RequestInfo | URL, init?: RequestInit) => {
    const query = JSON.parse(String(init?.body))
    if (query.view === 'exports') {
      assert.equal(query.version, usage.version)
      assert.equal(query.search, last.export_id)
      return Response.json({ ...query, definitions: {}, more: false, exports: [last] })
    }
    if (query.view !== 'locations') return Response.json(legacy)
    if (!query.export_id) return Response.json(locations)
    assert.equal(query.export_id, last.export_id)
    assert.equal(query.version, usage.version)
    return Response.json({ ...locations, total: 1, documents: 1, imports: 1 })
  })
  const request = { document: book, limit: 1 }
  await assert.rejects(() => referenceUsages(request, signal), RangeError)
  const { version } = await referenceUsages({ ...request, view: 'locations' }, signal)
  const candidates = await referenceExports({ ...request, version, search: last.export_id }, signal)
  const [choice] = exportOptions(candidates, undefined, count)
  const page = await referenceUsages({ ...request, version, view: 'locations', export_id: choice.id }, signal)
  assert.deepEqual(page.items, [selected])
})
