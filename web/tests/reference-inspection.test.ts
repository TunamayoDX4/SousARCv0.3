import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { EditorView } from 'prosemirror-view'
import type { Transaction } from 'prosemirror-state'
import { functionTarget } from '../src/editor/functionCells.ts'
import { selectedReference } from '../src/editor/referenceActions.ts'
import { inspectionPosition, selectInspectionAnchor } from '../src/editor/editorAnchors.ts'
import { newKey } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { ReaderHttpError } from '../src/reader/http.ts'
import { initialTabs, openInspectionTab, updateTab } from '../src/reader/tabs.ts'
import type { DocumentHeader, EditableBody, EditorTarget, Entry } from '../src/reader/types.ts'
import { confirmInspectionLocation, formulaLocation, referenceUsages,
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
  const view = {
    get state() { return state },
    dom: new Element(),
    nodeDOM: () => new Element(),
    dispatch: (tr: Transaction) => { state = state.apply(tr) },
    focus() {},
  } as unknown as EditorView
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
