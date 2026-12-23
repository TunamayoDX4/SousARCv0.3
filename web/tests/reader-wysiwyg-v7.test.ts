import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { createServer } from 'vite'
import { linkOutlineHeadings } from '../src/editor/linkOutlineTree.ts'
import { internalHref } from '../src/reader/documentLink.ts'
import { revealReaderAnchor, revealReaderInspection } from '../src/reader/readerAnchors.ts'
import { initialTabs, openEntryTab } from '../src/reader/tabs.ts'
import type { BlockNode, DocumentBody, Entry, SectionNode } from '../src/reader/types.ts'

const root = 'AAAAAAAAAAA'
const nested = 'BBBBBBBBBBA'
const documentKey = '11111111-1111-1111-1111-111111111111'
const href = internalHref(documentKey, nested)
const nestedSection: SectionNode = {
  type: 'section', anchor: nested, heading: { level: 2, title: '月影' }, children: [
    { type: 'paragraph', children: [{
      type: 'link', href, children: [{
        type: 'ruby', reading: 'つきかげ', children: [{
          type: 'text_color', color: '#3366cc', children: [{
            type: 'background_color', color: '#fff0aa', children: [{ type: 'text', text: '月影' }],
          }],
        }],
      }],
    }] },
  ],
}
const body: DocumentBody = {
  schema_version: 9,
  'doc-root': {
    type: 'section', anchor: root, heading: { level: 1, title: '本文' }, children: [
      { type: 'collapse', default_close: true, children: [
        { type: 'box', kind: 'important', children: [nestedSection] },
      ] },
      { type: 'collapse', default_close: false, title: '注意事項', children: [
        { type: 'box', kind: 'plain', children: [{ type: 'paragraph', children: [{ type: 'text', text: '続き' }] }] },
      ] },
    ],
  },
}

test('renders v9 frames and ruby with colors while keeping headings directly inside their anchored sections', async () => {
  const server = await createServer({
    root: fileURLToPath(new URL('../', import.meta.url)), configFile: false, appType: 'custom',
    server: { middlewareMode: true, ws: false },
  })
  try {
    const { DocumentContent } = await server.ssrLoadModule('/src/reader/DocumentContent.tsx') as
      typeof import('../src/reader/DocumentContent.tsx')
    const markup = renderToStaticMarkup(createElement(DocumentContent, { body, tabId: 7, onDocumentLink: () => {} }))
    assert.ok(markup.includes(`id="reader-anchor-7-${root}" data-anchor="${root}"><h1 class="reader-heading">本文</h1>`))
    assert.ok(markup.includes(`id="reader-anchor-7-${nested}" data-anchor="${nested}"><h2 class="reader-heading">月影</h2>`))
    assert.ok(markup.includes('<details class="reader-frame reader-collapse"><summary class="reader-frame-title">詳細</summary>'))
    assert.ok(markup.includes('<details class="reader-frame reader-collapse" open=""><summary class="reader-frame-title">注意事項</summary>'))
    assert.ok(markup.includes('data-kind="important"><div class="reader-frame-title">重要</div><div class="reader-frame-body">'))
    assert.ok(markup.includes('data-kind="plain"><div class="reader-frame-body">'))
    assert.ok(markup.includes(`href="${href}"><ruby>`))
    assert.ok(markup.includes('style="color:#3366cc"><span data-background-color="#fff0aa" style="background-color:#fff0aa">月影</span></span><rt>つきかげ</rt>'))
  } finally {
    await server.close()
  }
})

test('link outline treats nested frames as transparent while retaining section parents', () => {
  const wrapped: BlockNode = { type: 'quote', children: [{ type: 'list', ordered: false, children: [
    { type: 'list_item', children: body['doc-root'].children },
  ] }] }
  assert.deepEqual(linkOutlineHeadings({ ...body, 'doc-root': { ...body['doc-root'], children: [wrapped] } }), [
    { anchor: root, level: 1, title: '本文', children: [{ anchor: nested, level: 2, title: '月影', children: [] }] },
  ])
})

test('only body hits request expansion inside the anchor section', () => {
  const entry: Entry = { key: documentKey, parent: null, workshop: 'workshop', title: '本文', kind: 'page', id: null, scope: null }
  const tabs = initialTabs()
  assert.deepEqual(openEntryTab(tabs, 1, entry, 'workshop', nested).tabs[0].anchorRequest, { anchor: nested })
  assert.deepEqual(openEntryTab(tabs, 1, entry, 'workshop', nested, true).tabs[0].anchorRequest, { anchor: nested, bodySearch: true })
  assert.equal(openEntryTab(tabs, 1, entry, 'workshop', null, true).tabs[0].anchorRequest, undefined)
})

test('anchor navigation opens ancestor disclosures and body hits reveal frames in the matching section', t => {
  const css = Object.getOwnPropertyDescriptor(globalThis, 'CSS')
  Object.defineProperty(globalThis, 'CSS', { configurable: true, value: { escape: (value: string) => value } })
  t.after(() => {
    if (css) Object.defineProperty(globalThis, 'CSS', css)
    else Reflect.deleteProperty(globalThis, 'CSS')
  })
  function region(parentElement: object | null) {
    return { parentElement, open: false, matches: () => true }
  }
  const pane = { querySelector: (selector: string) => selector === `.reader-content :is(.reader-section, .reader-table)[data-anchor="${nested}"]` ? destination : null }
  const rootBody = region(pane)
  const outerFrame = region(rootBody)
  const destination = { parentElement: outerFrame, matches: () => true, querySelectorAll: () => [sectionBody, frame, descendantFrame] }
  const sectionBody = { open: false, closest: () => destination }
  const frame = { open: false, closest: () => destination }
  const descendantFrame = { open: false, closest: () => ({}) }

  assert.equal(revealReaderAnchor(pane as unknown as HTMLElement, 'missing'), null)
  assert.equal(revealReaderAnchor(pane as unknown as HTMLElement, nested), destination)
  assert.equal(rootBody.open, true)
  assert.equal(outerFrame.open, true)
  assert.equal(sectionBody.open, false)
  assert.equal(frame.open, false)

  assert.equal(revealReaderAnchor(pane as unknown as HTMLElement, nested, true), destination)
  assert.equal(sectionBody.open, true)
  assert.equal(frame.open, true)
  assert.equal(descendantFrame.open, false)
})

test('anchor destinations and disclosure expansion depend on the requested target', t => {
  const css = Object.getOwnPropertyDescriptor(globalThis, 'CSS')
  Object.defineProperty(globalThis, 'CSS', { configurable: true, value: { escape: (value: string) => value } })
  t.after(() => {
    if (css) Object.defineProperty(globalThis, 'CSS', css)
    else Reflect.deleteProperty(globalThis, 'CSS')
  })

  // The same key can survive a heading-to-paragraph conversion. Only an explicit
  // source request should reveal that paragraph and its enclosing disclosure.
  const sectionOrTable = `.reader-content :is(.reader-section, .reader-table)[data-anchor="${nested}"]`
  const source = `.reader-content :is(p, td, th, .reader-function)[data-source-key="${nested}"]`
  const insertion = `.reader-content .reference-view[data-anchor="${nested}"]`
  const formula = `.reader-content :is(td, .reader-function-output)[data-anchor="${nested}"]`
  const link = `.reader-content a[data-link-key="${nested}"]`
  for (const selector of [sectionOrTable, source, insertion, formula, link]) {
    const pane = { querySelector: (query: string) => query === selector ? destination : null }
    const disclosure = { parentElement: pane, open: false, matches: () => true }
    const destination = {
      parentElement: disclosure, dataset: { reference: 'import' }, matches: () => false,
      closest: () => ({ getAttribute: () => root }),
    }
    const element = pane as unknown as HTMLElement

    assert.equal(revealReaderAnchor(element, nested), selector === sectionOrTable ? destination : null)
    assert.equal(disclosure.open, selector === sectionOrTable)
    disclosure.open = false

    assert.equal(revealReaderAnchor(element, nested, false, 'source'),
      selector === sectionOrTable || selector === source ? destination : null)
    assert.equal(disclosure.open, selector === sectionOrTable || selector === source)
    disclosure.open = false

    assert.equal(revealReaderAnchor(element, nested, false, 'insertion'), selector === insertion ? destination : null)
    assert.equal(disclosure.open, selector === insertion)
    disclosure.open = false

    assert.equal(revealReaderAnchor(element, nested, true, 'insertion'), selector === insertion ? destination : null)
    assert.equal(disclosure.open, selector === insertion)
    disclosure.open = false

    const inspection = { key: nested, revision: 'revision', kind: 'import' } as const
    assert.equal(revealReaderInspection(element, root, inspection), selector === insertion ? destination : null)
    assert.equal(disclosure.open, selector === insertion)
    disclosure.open = false

    assert.equal(revealReaderInspection(element, root, { ...inspection, kind: 'formula' }), selector === formula ? destination : null)
    assert.equal(disclosure.open, selector === formula)
    disclosure.open = false

    const inspectedLink = { ...inspection, kind: 'link' } as const
    assert.equal(revealReaderInspection(element, root, inspectedLink), selector === link ? destination : null)
    assert.equal(disclosure.open, selector === link)
    disclosure.open = false
    assert.equal(revealReaderInspection(element, 'other-section', inspectedLink), null)
    assert.equal(revealReaderInspection(element, 'other-section', inspection), null)
    assert.equal(revealReaderInspection(element, root, { ...inspection, kind: 'retrieve' }), null)
    assert.equal(disclosure.open, false)
  }
})
