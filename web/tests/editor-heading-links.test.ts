import assert from 'node:assert/strict'
import { mock, test } from 'node:test'
import type { EditorView } from 'prosemirror-view'
import { followEditorAnchor, scrollEditorAnchor } from '../src/editor/editorAnchors.ts'
import type { EditorApi } from '../src/editor/editorApi.ts'
import { EditorClipboard } from '../src/editor/editorClipboard.ts'
import { copyHeadingLinkId } from '../src/editor/editorMenuConfig.ts'
import { registerEditorMenu } from '../src/editor/editorMenuTarget.ts'
import { EditorSession } from '../src/editor/session.ts'
import { createEditorState } from '../src/editor/state.ts'
import { tableAxisActions } from '../src/editor/tableAxis.ts'
import { ReaderHttpError } from '../src/reader/api.ts'
import { resolveMenu } from '../src/reader/menuStack.ts'
import type { BlockNode, EditableBody, EditSnapshot, EditorTarget, Entry, HeadingLevel } from '../src/reader/types.ts'

const key = (index: number) => Buffer.from([0, 0, 0, 0, 0, 0, 0, index]).toString('base64url')
const book: Entry = { key: 'book', kind: 'book', title: '親', id: 'book', workshop: 'ws', parent: null, scope: null }
const page: Entry = { ...book, key: 'page', kind: 'page', title: '原稿', id: 'page', parent: book.key }
const update: EditorTarget = { mode: 'update', entry: page, sessionId: 'tab' }

function section(index: number, level: HeadingLevel = 2): BlockNode<true> {
  return { type: 'section', anchor: key(index), heading: { level, title: '同じ見出し' }, children: [] }
}

function body(...children: BlockNode<true>[]): EditableBody {
  return { schema_version: 9, 'doc-root': { type: 'section', anchor: key(0), heading: { level: 1, title: '本文' }, children } }
}

function fixture(initial: EditableBody) {
  let stored: unknown = null
  const server = { latest: { entry: page, revision: '0', body: initial } as EditSnapshot }
  const api: EditorApi = {
    async findReceipt() { return null },
    async parent(requested) { assert.equal(requested, book.key); return book },
    async load(requested) { assert.equal(requested, page.key); return server.latest },
    async write(command) {
      const revision = String(Number(server.latest.revision) + 1)
      server.latest = { entry: page, revision, body: command.payload.body ?? server.latest.body }
      return { entry: page, revision }
    },
  }
  const open = (target = update) => new EditorSession('owner', target, {
    api, openStore: async () => ({
      async read<T>() { return structuredClone(stored) as T | null },
      async write(_session, _target, value) { stored = structuredClone(value) },
      async remove() { stored = null },
      async candidates() { return [] },
    }),
  })
  return { api, open, server }
}

test('the body menu copies by saved section anchor from H1–H6, including equal titles', async t => {
  const levels: HeadingLevel[] = [1, 2, 3, 4, 5, 6]
  const initial = body(...levels.map(level => section(level, level)))
  const editor = fixture(initial).open()
  await editor.open()
  const draft = body(...initial['doc-root'].children, section(7))
  editor.changeBody(draft)

  const state = createEditorState(draft)
  const dom = { parentElement: null, contains: (node: { parentElement: unknown }): boolean => node.parentElement === dom }
  const view = { state, dom } as unknown as EditorView
  const clipboard = new EditorClipboard(view, tableAxisActions, () => {})
  const copy = mock.fn<(anchor: string) => void>()
  t.after(registerEditorMenu(view, tableAxisActions, clipboard, () => {},
    anchor => editor.savedHeadingEntry(anchor) ? () => copy(anchor) : undefined))

  function menu(level: number, anchor: string, bodyHeading = true) {
    const wrapper = {
      parentElement: dom, matches: (selector: string) => selector === 'section.reader-section[data-anchor]',
      getAttribute: () => anchor,
    }
    const heading = {
      parentElement: wrapper, matches: () => false,
      closest(selector: string): unknown {
        const enablesLevel = new RegExp(`\\bh${level}\\b`).test(selector)
        return bodyHeading && enablesLevel && selector.includes('.reader-heading') ? this : null
      },
    } as unknown as Element
    return resolveMenu({ element: heading, x: 0, y: 0, keyboard: true })
      .find(item => item.kind === 'action' && item.id === copyHeadingLinkId)
  }

  for (const level of levels) {
    const action = menu(level, key(level))
    assert.ok(action?.kind === 'action')
    assert.equal(action.label, '見出しへのリンクをコピー')
    action.run()
  }
  assert.deepEqual(copy.mock.calls.map(call => call.arguments[0]), levels.map(key))
  assert.equal(menu(1, key(1), false), undefined)
  assert.equal(menu(2, key(7)), undefined)
  await editor.save()
  assert.equal(menu(2, key(7))?.kind, 'action')
  assert.equal(view.state, state)
})

test('restored drafts and conflicts use the latest confirmed sections instead of persisted draft anchors', async () => {
  const table: BlockNode<true> = { type: 'table', header: { metadata: { key: key(3) }, settings: {} }, body: { rows: [
    { type: 'table_row', key: key(4), cols: [
      { type: 'table_cell', key: key(5), children: [] },
    ] },
  ] } }
  const { open, api, server } = fixture(body(section(1)))
  const first = open()
  await first.open()
  first.changeBody(body(section(1), section(2), table))
  await first.whenQuiet()

  const restored = open()
  await restored.open()
  assert.equal(restored.savedHeadingEntry(key(1)), page)
  assert.equal(restored.savedHeadingEntry(key(2)), null)
  assert.deepEqual(restored.getSnapshot().draft?.body, first.getSnapshot().draft?.body)

  api.write = async () => { throw new ReaderHttpError(409) }
  server.latest = { ...server.latest, revision: '1', body: body(section(2), table) }
  await restored.save()
  assert.equal(restored.getSnapshot().conflict?.revision, '1')
  function assertSavedAnchors() {
    assert.equal(restored.savedHeadingEntry(key(1)), null)
    assert.equal(restored.savedHeadingEntry(key(2)), page)
    assert.equal(restored.savedHeadingEntry(key(3)), null)
  }
  assertSavedAnchors()
  restored.rebaseConflict()
  assertSavedAnchors()
  await restored.whenQuiet()
})

test('a successful creation confirms only the submitted anchors for the new document', async () => {
  const { open, api } = fixture(body())
  const editor = open({ mode: 'create', entry: book, sessionId: 'new-page' })
  await editor.open()
  editor.changeTitle('子ページ')
  editor.changeBody(body(section(1)))
  assert.equal(editor.savedHeadingEntry(key(1)), null)

  const submit = api.write
  const started = Promise.withResolvers<void>()
  const finish = Promise.withResolvers<void>()
  api.write = async (command, signal) => {
    started.resolve()
    await finish.promise
    return submit(command, signal)
  }
  const pending = editor.save()
  await started.promise
  editor.changeBody(body(section(1), section(2)))
  finish.resolve()
  await pending
  assert.equal(editor.savedHeadingEntry(key(1)), page)
  assert.equal(editor.savedHeadingEntry(key(2)), null)
  assert.equal(editor.getSnapshot().dirty, true)
})

test('a retried receipt does not make anchors from a superseded revision copyable', async () => {
  const { api, open, server } = fixture(body(section(1)))
  const editor = open()
  await editor.open()
  editor.changeBody(body(section(2)))
  api.write = async () => { throw new Error('Lost response') }
  assert.equal(await editor.save(), null)
  assert.equal(editor.getSnapshot().pending, true)
  assert.equal(editor.savedHeadingEntry(key(2)), null)

  editor.changeBody(body(section(2), section(3)))
  api.write = async () => ({ entry: page, revision: '1' })
  server.latest = { entry: page, revision: '2', body: body(section(4)) }
  await editor.save()
  assert.equal(editor.getSnapshot().conflict?.revision, '2')
  assert.equal(editor.savedHeadingEntry(key(2)), null)
  assert.equal(editor.savedHeadingEntry(key(3)), null)
  assert.equal(editor.savedHeadingEntry(key(4)), page)
})

test('DOM fallback waits for displayed editor DOM and distinguishes ordinary anchors from insertion anchors', () => {
  const sectionScroll = mock.fn()
  const tableScroll = mock.fn()
  const referenceScroll = mock.fn()
  const options = { block: 'start', inline: 'nearest' }
  let visible = false
  const querySelector = mock.fn((selector: string) => {
    const ordinary = (anchor: string) => `:is(section.reader-section, .reader-table)[data-anchor="${anchor}"]:not(.editor-reference *)`
    if (selector === ordinary(key(1))) return { scrollIntoView: sectionScroll }
    if (selector === ordinary(key(2))) return { scrollIntoView: tableScroll }
    if (selector === `.editor-reference > .reference-view[data-anchor="${key(4)}"]`) return { scrollIntoView: referenceScroll }
    return null
  })
  const surface = { isConnected: true, getClientRects: () => visible ? [{}] : [], querySelector } as unknown as HTMLElement

  assert.equal(scrollEditorAnchor(surface, key(1)), 'hidden')
  assert.equal(querySelector.mock.callCount(), 0)
  visible = true
  assert.equal(scrollEditorAnchor(surface, key(1)), 'scrolled')
  assert.equal(scrollEditorAnchor(surface, key(2)), 'scrolled')
  assert.equal(scrollEditorAnchor(surface, key(3)), 'missing')
  assert.equal(scrollEditorAnchor(surface, key(4)), 'missing')
  assert.equal(scrollEditorAnchor(surface, key(4), null, 'source'), 'missing')
  assert.equal(scrollEditorAnchor(surface, key(4), null, 'insertion'), 'scrolled')
  assert.equal(scrollEditorAnchor(surface, key(1), null, 'insertion'), 'missing')
  assert.equal(scrollEditorAnchor(surface, key(2), null, 'insertion'), 'missing')
  assert.equal(scrollEditorAnchor(surface, '"] *'), 'missing')
  assert.equal(querySelector.mock.callCount(), 8)
  assert.deepEqual(sectionScroll.mock.calls.map(call => call.arguments), [[options]])
  assert.deepEqual(tableScroll.mock.calls.map(call => call.arguments), [[options]])
  assert.deepEqual(referenceScroll.mock.calls.map(call => call.arguments), [[options]])
})

test('editor movement checks the draft before DOM lookup and scrolls the authored node when allowed', t => {
  const draft = body({ type: 'paragraph', key: key(1), children: [
    { type: 'inline_reference', key: key(3), ref: { kind: 'import',
      document: '01900123-4567-7000-8000-000000000001', export_id: '01900123-4567-7000-8000-000000000002' } },
  ] }, section(2), { type: 'block_reference', key: key(4), ref: { kind: 'index' } })
  const state = createEditorState({ ...draft, schema_version: 13 })
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'HTMLElement')
  class Element {
    scrollIntoView = mock.fn()
    getClientRects() { return [{}] }
  }
  Object.defineProperty(globalThis, 'HTMLElement', { value: Element, configurable: true })
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, 'HTMLElement', previous)
    else Reflect.deleteProperty(globalThis, 'HTMLElement')
  })
  const authored = new Map([1, 3, 4].map(index => [key(index), new Element()]))
  const rendered = new Element()
  const nodeDOM = mock.fn((pos: number) => {
    const node = state.doc.nodeAt(pos)!
    return authored.get(node.attrs.key) ?? null
  })
  let visible = false
  const querySelector = mock.fn(() => rendered)
  const surface = {
    isConnected: true, getClientRects: () => visible ? [{}] : [], querySelector,
    contains: (node: Element) => Array.from(authored.values()).includes(node),
  } as unknown as HTMLElement
  const view = { state, dom: surface, nodeDOM } as unknown as EditorView
  assert.equal(followEditorAnchor(surface, view, { anchor: key(1), target: 'source' }), 'hidden')
  assert.equal(nodeDOM.mock.callCount(), 0)
  visible = true
  assert.equal(followEditorAnchor(surface, view, { anchor: key(1) }), 'missing')
  assert.equal(followEditorAnchor(surface, view, { anchor: key(1), target: 'insertion' }), 'missing')
  for (const index of [3, 4]) {
    assert.equal(followEditorAnchor(surface, view, { anchor: key(index) }), 'missing')
    assert.equal(followEditorAnchor(surface, view, { anchor: key(index), target: 'source' }), 'missing')
  }
  assert.equal(followEditorAnchor(surface, view, { anchor: key(5) }), 'missing')
  assert.equal(nodeDOM.mock.callCount(), 0)
  assert.equal(followEditorAnchor(surface, view, { anchor: key(1), target: 'source' }), 'scrolled')
  assert.equal(followEditorAnchor(surface, view, { anchor: key(3), target: 'insertion' }), 'scrolled')
  assert.equal(followEditorAnchor(surface, view, { anchor: key(4), target: 'insertion' }), 'scrolled')
  assert.equal(nodeDOM.mock.callCount(), 3)
  for (const element of authored.values()) assert.equal(element.scrollIntoView.mock.callCount(), 1)
  assert.equal(rendered.scrollIntoView.mock.callCount(), 0)
  assert.equal(querySelector.mock.callCount(), 0)
  // A fallback is allowed once the model has identified the section.
  assert.equal(followEditorAnchor(surface, view, { anchor: key(2) }), 'scrolled')
  assert.equal(querySelector.mock.callCount(), 1)
  assert.equal(rendered.scrollIntoView.mock.callCount(), 1)
})
