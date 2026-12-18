import assert from 'node:assert/strict'
import { test } from 'node:test'
import { GapCursor } from 'prosemirror-gapcursor'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { NodeSelection, TextSelection, type Command, type Transaction } from 'prosemirror-state'
import { DecorationSet, type EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { blockCursorPlugin } from '../src/editor/blockCursor.ts'
import { dispatchBlockChange } from '../src/editor/blockDeletion.ts'
import { EditorClipboard, sameClipboardTarget } from '../src/editor/editorClipboard.ts'
import { editorInputPlugin } from '../src/editor/editorInput.ts'
import { editorTarget, registerEditorMenu } from '../src/editor/editorMenuTarget.ts'
import { canInsertImage, changeImagePlacement, changeSelectedImage, insertImage, replaceSelectedImage, selectedImage,
  type ImageRequest } from '../src/editor/imageActions.ts'
import { imageBlockView } from '../src/editor/imageBlock.ts'
import { defaultImageSettings, imageTextIssue, parseClipboardImage, validImageThumbnail,
  validThumbnailDimension } from '../src/editor/imageSettings.ts'
import { identityPlugin } from '../src/editor/identity.ts'
import { schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'
import { tableAxisActions } from '../src/editor/tableAxis.ts'
import { toolbarTabs } from '../src/editor/toolbarConfig.ts'
import { toolbarCommands } from '../src/editor/toolbarCommands.ts'
import { imageDeletedEvent, imageUrl, type AccountImage, type ImageSettings } from '../src/images/types.ts'
import { resolveMenu } from '../src/reader/menuStack.ts'
import type { BlockNode, EditableBody, InlineNode } from '../src/reader/types.ts'

type Block = BlockNode<true>
const assetKey = '019b2a41-72c4-7000-8000-123456789abc'
const replacementKey = '019b2a41-72c4-7000-8000-123456789abd'
const settings: ImageSettings = {
  image_key: assetKey, viewer_enabled: true, alt: '代替テキスト', element_description: '画像の説明',
  thumbnail: { width: '320px', height: '20em' },
}
const image: Extract<Block, { type: 'image' }> = { type: 'image', key: 'first', ...settings }
const inlineImage: Extract<InlineNode<true>, { type: 'inline_image' }> = { ...image, type: 'inline_image' }
const paragraph: Extract<Block, { type: 'paragraph' }> = { type: 'paragraph', key: 'next', children: [{ type: 'text', key: 'text', text: '本文' }] }

function body(schema_version: EditableBody['schema_version'], children: Block[]): EditableBody {
  return { schema_version, 'doc-root': {
    type: 'section', anchor: 'root', heading: { level: 1, title: '原稿' }, children,
  } }
}

function editor(initial: EditableBody) {
  let state = createEditorState(initial)
  const view = {
    get state() { return state },
    dispatch(tr: Transaction) { state = state.apply(tr) },
    focus() {},
    editable: true,
  } as EditorView
  function run(command: Command) {
    return command(state, tr => dispatchBlockChange(view, tr), view)
  }
  function selectImage(key = image.key) {
    let found: number | undefined
    state.doc.descendants((node, pos) => {
      if ((node.type === schema.nodes.image || node.type === schema.nodes.inline_image) && node.attrs.key === key) found = pos
    })
    assert.notEqual(found, undefined)
    view.dispatch(state.tr.setSelection(NodeSelection.create(state.doc, found!)))
  }
  function history(command: Command) { assert.ok(command(state, view.dispatch, view)) }
  return { view, run, selectImage, history, read: () => docToBody(state.doc) }
}

test('images round-trip under section, quote, list item, collapse and box in v9', () => {
  const embedded: Block = { type: 'section', anchor: 'section', heading: { level: 2, title: '節' }, children: [
    { type: 'quote', key: 'quote', children: [{ type: 'list', key: 'list', ordered: false, children: [
      { type: 'list_item', key: 'list-item', children: [
        { type: 'collapse', key: 'collapse', default_close: true, children: [
          { type: 'box', key: 'box', kind: 'note', children: [image] },
        ] },
      ] },
    ] }] },
  ] }
  const children: Block[] = [
    { type: 'horizontal_rule', key: 'rule' }, embedded,
    { type: 'image', key: 'second', image_key: assetKey, alt: '', element_description: '', viewer_enabled: false },
  ]
  for (const version of [9] as const) {
    const doc = bodyToDoc(body(version, children))
    doc.check()
    assert.deepEqual(docToBody(doc), body(9, children))
    const node = doc.child(0).lastChild!
    assert.ok(node.isBlock && node.isLeaf && NodeSelection.isSelectable(node))
    assert.equal(node.textContent, '')
  }
  assert.deepEqual(docToBody(bodyToDoc(body(9, [paragraph]))), body(9, [paragraph]))
})

test('inserts at the saved caret and restores a safe trailing caret on redo', () => {
  const { view, run, history, read } = editor(body(9, [paragraph]))
  const first = 1 + view.state.doc.child(0).child(0).nodeSize
  view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, first + 3)))
  const before = view.state.selection
  assert.ok(canInsertImage(view.state))
  assert.ok(run(insertImage(settings, 'block')))
  const inserted = read()
  assert.equal(inserted.schema_version, 9)
  assert.deepEqual(inserted['doc-root'].children.map(block => block.type), ['paragraph', 'image'])
  const block = inserted['doc-root'].children[1]
  assert.ok(block.type === 'image' && block.key)
  assert.ok(view.state.selection instanceof GapCursor)
  assert.equal(view.state.selection.$head.nodeBefore?.type, schema.nodes.image)
  assert.equal(undoDepth(view.state), 1)
  history(undo)
  assert.deepEqual(read(), body(9, [paragraph]))
  assert.ok(view.state.selection.eq(before))
  history(redo)
  assert.deepEqual(read(), inserted)
  assert.ok(view.state.selection instanceof GapCursor)
  assert.equal(view.state.selection.$head.nodeBefore?.type, schema.nodes.image)
})

test('reconfiguration and replacement preserve the node key, selection and separate history entries', () => {
  const { view, run, selectImage, history, read } = editor(body(9, [image]))
  selectImage()
  const original = view.state.selection
  const changed = { image_key: assetKey, viewer_enabled: false, alt: '', element_description: '更新した説明\n2行目' }
  assert.ok(run(changeSelectedImage(changed)))
  const expected = { type: 'image', key: image.key, ...changed }
  assert.deepEqual(read()['doc-root'].children, [expected])
  assert.ok(view.state.selection.eq(original))
  assert.ok(run(replaceSelectedImage(replacementKey)))
  const replaced = { ...expected, image_key: replacementKey }
  assert.deepEqual(read()['doc-root'].children, [replaced])
  assert.ok(view.state.selection.eq(original))
  assert.equal(undoDepth(view.state), 2)
  assert.ok(run(replaceSelectedImage(replacementKey)))
  assert.equal(undoDepth(view.state), 2)
  history(undo)
  assert.deepEqual(read()['doc-root'].children, [expected])
  history(undo)
  assert.deepEqual(read()['doc-root'].children, [image])
  assert.ok(view.state.selection.eq(original))
  history(redo)
  history(redo)
  assert.deepEqual(read()['doc-root'].children, [replaced])
  assert.ok(view.state.selection.eq(original))
})

function input(view: EditorView, key: string) {
  return editorInputPlugin.props.handleKeyDown!.call(editorInputPlugin, view, { key, target: view.dom } as unknown as KeyboardEvent)
}

test('image end navigation and Enter stay in the container, including when the image is its only block', () => {
  const quote: Block = { type: 'quote', key: 'quote', children: [image] }
  const { view, selectImage, read, history } = editor(body(9, [quote, paragraph]))
  selectImage()
  const before = view.state.doc
  const keyDown = (key: string) => blockCursorPlugin.props.handleKeyDown!.call(
    blockCursorPlugin, view, { key } as KeyboardEvent)
  assert.ok(keyDown('ArrowRight'))
  assert.ok(view.state.selection instanceof GapCursor)
  assert.equal(view.state.selection.$head.parent.type, schema.nodes.quote)
  assert.equal(view.state.doc, before)
  assert.equal(undoDepth(view.state), 0)
  assert.ok(keyDown('Enter'))
  assert.equal(view.state.selection.$head.parent.type, schema.nodes.paragraph)
  assert.equal(view.state.selection.$head.node(-1).type, schema.nodes.quote)
  history(undo)
  selectImage()
  assert.ok(input(view, 'Enter'))
  const children = read()['doc-root'].children[0]
  assert.ok(children.type === 'quote')
  assert.deepEqual(children.children.map(node => node.type), ['image', 'paragraph'])
})

test('Delete and Backspace remove just the document reference and undo restores its selection', () => {
  for (const key of ['Delete', 'Backspace']) {
    const { view, selectImage, read, history } = editor(body(9, [image]))
    selectImage()
    const original = view.state.selection
    assert.ok(input(view, key))
    assert.deepEqual(read(), body(9, []))
    history(undo)
    assert.deepEqual(read(), body(9, [image]))
    assert.ok(view.state.selection.eq(original))
    history(redo)
    assert.deepEqual(read(), body(9, []))
  }
})

test('rich clipboard serialization and paste preserve settings but assign a new document node key', () => {
  const from = editor(body(9, [image]))
  from.selectImage()
  const selected = selectedImage(from.view.state)!
  const node = selected.node
  const output = node.type.spec.toDOM!(node)
  assert.deepEqual(output, ['figure', { 'data-ssdf-image': JSON.stringify(settings) },
    ['p', settings.alt], ['figcaption', settings.element_description]])
  assert.equal(node.textContent, `${settings.alt}\n${settings.element_description}`)
  assert.doesNotMatch(JSON.stringify(output), /\/api\/v1\/images/)
  const to = editor(body(9, []))
  const copy = identityPlugin.props.transformPasted!.call(identityPlugin, selected.content(), to.view, false)
  assert.ok(identityPlugin.props.handlePaste!.call(identityPlugin, to.view, {} as ClipboardEvent, copy))
  const copied = to.read()['doc-root'].children[0]
  assert.ok(copied.type === 'image')
  assert.notEqual(copied.key, image.key)
  assert.deepEqual(copied, { ...image, key: copied.key })
  assert.equal(to.read().schema_version, 9)
})

test('image context actions preserve the selection on cancel and reject a stale target', t => {
  const { view, selectImage, read } = editor(body(9, [image, paragraph]))
  const dom = { pos: 1 + view.state.doc.child(0).child(0).nodeSize, childNodes: [] as unknown[] }
  const wrapper = { parentElement: dom, parentNode: dom, matches: (s: string) => s.includes('.editor-image') }
  dom.childNodes.push(wrapper)
  const element = {
    parentElement: wrapper, matches: () => false, closest(s: string) { return wrapper.matches(s) ? wrapper : null },
  } as unknown as Element
  const mounted = Object.assign(view, { dom, posAtDOM: (parent: typeof dom) => parent.pos })
  const clipboard = new EditorClipboard(mounted, tableAxisActions, () => {})
  const requests: ImageRequest[] = []
  t.after(registerEditorMenu(mounted, tableAxisActions, clipboard, () => assert.fail('unexpected confirmation'),
    undefined, undefined, request => requests.push(request)))
  const hit = { element, x: 1, y: 1, keyboard: false }
  const target = editorTarget(mounted, hit, tableAxisActions)!
  const items = resolveMenu(hit)
  assert.ok(target.state.selection instanceof NodeSelection)
  selectImage()
  for (const action of ['settings', 'replace']) {
    const item = items.find(item => item.kind === 'action' && item.id === `image-${action}`)
    assert.ok(item?.kind === 'action' && !item.disabled)
    item.run()
    assert.equal(requests.at(-1)?.action, action)
    const beforeCancel = requests.at(-1)!.state
    assert.ok(sameClipboardTarget(mounted, beforeCancel))
    assert.deepEqual(read(), body(9, [image, paragraph]))
    assert.equal(undoDepth(view.state), 0)
  }
  view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, 2)))
  assert.equal(sameClipboardTarget(mounted, requests[0].state), false)
  const replace = items.find(item => item.kind === 'action' && item.id === 'image-replace')
  assert.ok(replace?.kind === 'action')
  replace.run()
  assert.equal(requests.length, 2)
  selectImage()
  const conversion = items.find(item => item.kind === 'action' && item.label === 'インライン画像にする')
  assert.ok(conversion?.kind === 'action' && !conversion.disabled)
  conversion.run()
  assert.equal(selectedImage(view.state)?.node.type, schema.nodes.inline_image)
  assert.equal(selectedImage(view.state)?.node.attrs.key, image.key)
  assert.equal(undoDepth(view.state), 1)
  const [converted] = read()['doc-root'].children
  assert.deepEqual(converted, { ...paragraph, children: [inlineImage, ...paragraph.children] })
})

test('ribbon and field validation use the image contract', () => {
  const insert = toolbarTabs.find(tab => tab.id === 'insert')
  assert.equal(toolbarCommands.image.label, '画像')
  assert.deepEqual(insert?.groups?.at(-1)?.commandKeys?.image, ['1'])
  const account = { key: assetKey, display_name: '登録名' } as AccountImage
  assert.deepEqual(defaultImageSettings(account), {
    image_key: assetKey, viewer_enabled: true, alt: '登録名', element_description: '',
  })
  for (const good of ['1px', '0.001em', '99999.999px']) assert.ok(validThumbnailDimension(good), good)
  for (const bad of ['0px', '0.000em', '.1px', '123456px', '1.2345em', '1PX', '2 rem', '-1em', '1px\n']) {
    assert.equal(validThumbnailDimension(bad), false, bad)
  }
  assert.equal(validImageThumbnail({}), false)
  assert.equal(validImageThumbnail({ height: '20em' }), true)
  assert.equal(imageTextIssue(settings, 60, 200), '')
  assert.ok(imageTextIssue(settings, 61, 200))
  assert.ok(imageTextIssue(settings, 60, 201))
  assert.ok(imageTextIssue({ ...settings, alt: '1行目\u20282行目' }, 12, 200))
  assert.deepEqual(parseClipboardImage(JSON.stringify(settings)), settings)
  assert.equal(parseClipboardImage(JSON.stringify({ ...settings, image_key: '/external/image' })), null)
  assert.equal(parseClipboardImage(JSON.stringify({ ...settings, thumbnail: { width: '1%' } })), null)
})

class ElementStub extends EventTarget {
  children: ElementStub[] = []
  hidden = false
  textContent = ''
  alt = ''
  src = ''
  style: Record<string, string> = {}

  appendChild(child: ElementStub) { this.children.push(child); return child }
}

test('the editor image falls back on load errors and deletion without losing its caption', () => {
  const events = new EventTarget()
  const ownerDocument = { createElement: () => new ElementStub(), defaultView: events }
  const view = { dom: { ownerDocument } } as unknown as EditorView
  const node = schema.nodes.image.create(settings)
  const createView = () => imageBlockView(node, view, () => 0, [], DecorationSet.empty)
  const first = createView()
  const second = createView()
  for (const rendered of [first, second]) {
    const [img, fallback, caption] = (rendered.dom as unknown as ElementStub).children
    assert.equal(img.alt, settings.alt)
    assert.equal(img.src, imageUrl(assetKey))
    assert.equal(img.style.maxWidth, 'min(100%, 320px)')
    assert.equal(img.style.maxHeight, '20em')
    assert.equal(fallback.hidden, true)
    assert.equal(caption.textContent, settings.element_description)
  }
  const [img, fallback, caption] = (first.dom as unknown as ElementStub).children
  const [secondImg, secondFallback] = (second.dom as unknown as ElementStub).children
  events.dispatchEvent(new CustomEvent(imageDeletedEvent, { detail: replacementKey }))
  assert.equal(img.hidden, false)
  img.dispatchEvent(new Event('error'))
  assert.equal(img.hidden, true)
  assert.equal(fallback.hidden, false)
  assert.equal(fallback.textContent, settings.alt)
  assert.equal(caption.textContent, settings.element_description)
  events.dispatchEvent(new CustomEvent(imageDeletedEvent, { detail: assetKey }))
  assert.equal(secondImg.hidden, true)
  assert.equal(secondFallback.hidden, false)
  assert.ok(second.update!(schema.nodes.image.create({ ...settings, alt: '新しい代替テキスト' }), [], DecorationSet.empty))
  assert.equal(secondFallback.textContent, '新しい代替テキスト')
  assert.equal(second.update!(schema.nodes.image.create({ ...settings, image_key: replacementKey }), [], DecorationSet.empty), false)
  first.destroy!()
  second.destroy!()
  const restored = createView()
  const [restoredImg, restoredFallback] = (restored.dom as unknown as ElementStub).children
  assert.equal(restoredImg.src, '')
  assert.equal(restoredFallback.hidden, false)
  assert.equal(restoredFallback.textContent, settings.alt)
  restored.destroy!()
})

function cellBody(...children: InlineNode<true>[]): EditableBody {
  return body(9, [{ type: 'table', header: { metadata: { key: 'table' }, settings: {} },
    body: { rows: [{ type: 'table_row', key: 'row', cols: [{ type: 'table_cell', key: 'cell', children }] }] },
  }])
}

test('inserting an inline image in a cell preserves the text and allows undo and redo', () => {
  for (const content of [paragraph.children, []]) {
    const { view, run, read, history } = editor(cellBody(...content))
    let pos = -1
    view.state.doc.descendants((node, at) => { if (node.type === schema.nodes.table_cell) pos = at })
    const offset = content.length ? 1 : 0
    view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, pos + 1 + offset)))
    assert.ok(canInsertImage(view.state))
    assert.equal(canInsertImage(view.state, 'block'), false)
    const original = read()
    assert.ok(run(insertImage(settings)))
    const inserted = read()
    const table = inserted['doc-root'].children[0]
    assert.ok(table.type === 'table')
    const cell = table.body.rows[0].cols[0]
    assert.ok(cell.type === 'table_cell')
    assert.deepEqual(cell.children.map(node => node.type), offset ? ['text', 'inline_image', 'text'] : ['inline_image'])
    if (offset) {
      const [left, , right] = cell.children
      assert.deepEqual(left, { ...paragraph.children[0], text: '本' })
      assert.ok(right.type === 'text' && right.text === '文')
      assert.notEqual(left.key, right.key)
    }
    assert.ok(view.state.selection instanceof TextSelection)
    assert.equal(view.state.selection.head, pos + 1 + offset + 1)
    view.state.doc.check()
    history(undo)
    assert.deepEqual(read(), original)
    history(redo)
    assert.deepEqual(read(), inserted)
    view.state.doc.check()
  }
})

test('deleting the only image of a cell leaves an empty cell and undo restores the image', () => {
  for (const key of ['Delete', 'Backspace']) {
    const { view, selectImage, read, history } = editor(cellBody(inlineImage))
    selectImage()
    const original = read()
    const selected = view.state.selection
    assert.ok(input(view, key))
    const table = read()['doc-root'].children[0]
    assert.ok(table.type === 'table')
    const cell = table.body.rows[0].cols[0]
    assert.ok(cell.type === 'table_cell')
    assert.deepEqual(cell.children, [])
    assert.ok(view.state.selection instanceof TextSelection)
    assert.equal(view.state.selection.$head.parent.attrs.key, cell.key)
    assert.equal(view.state.selection.$head.parent.content.size, 0)
    view.state.doc.check()
    history(undo)
    assert.deepEqual(read(), original)
    assert.ok(view.state.selection.eq(selected))
    history(redo)
    view.state.doc.check()
  }
})

test('typing at the trailing caret of an image-only cell keeps the image and text in the cell', () => {
  const { view, selectImage } = editor(cellBody(inlineImage))
  selectImage()
  view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, view.state.selection.to)))
  view.dispatch(view.state.tr.insertText('本文'))
  assert.equal(view.state.selection.$head.parent.type, schema.nodes.table_cell)
  assert.deepEqual(view.state.selection.$head.parent.children.map(node => node.type.name), ['inline_image', 'text'])
  assert.equal(view.state.selection.$head.parent.lastChild?.text, '本文')
  view.state.doc.check()
})

test('inline insertion preserves a selected range and uses its active end in both directions', () => {
  for (const reversed of [false, true]) {
    const { view, run, read, history } = editor(body(9, [paragraph]))
    const start = 2 + view.state.doc.child(0).child(0).nodeSize
    const [anchor, head] = reversed ? [start + 1, start] : [start, start + 1]
    view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, anchor, head)))
    const original = view.state.selection
    assert.ok(run(insertImage(settings)))
    const [p] = read()['doc-root'].children
    assert.ok(p.type === 'paragraph')
    assert.deepEqual(p.children.map(child => child.type), reversed ? ['inline_image', 'text'] : ['text', 'inline_image', 'text'])
    assert.equal(p.children.map(child => child.type === 'text' ? child.text : '').join(''), '本文')
    assert.equal(view.state.selection.head, head + 1)
    assert.equal(p.key, paragraph.key)
    history(undo)
    assert.deepEqual(read(), body(9, [paragraph]))
    assert.ok(view.state.selection.eq(original))
    history(redo)
    assert.deepEqual(read()['doc-root'].children, [p])
  }
})

test('block insertion splits at the active end, keeping the first remaining paragraph key', () => {
  for (const offset of [0, 1, 2]) {
    const { view, run, read, history } = editor(body(9, [paragraph]))
    const start = 2 + view.state.doc.child(0).child(0).nodeSize
    view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, start, start + offset)))
    assert.ok(run(insertImage(settings, 'block')))
    const blocks = read()['doc-root'].children
    assert.deepEqual(blocks.map(block => block.type), [
      ...(offset > 0 ? ['paragraph'] : []), 'image', ...(offset < 2 ? ['paragraph'] : []),
    ])
    const paragraphs = blocks.filter(block => block.type === 'paragraph')
    assert.equal(paragraphs[0].key, paragraph.key)
    assert.equal(paragraphs.flatMap(block => block.children).map(child => child.type === 'text' ? child.text : '').join(''), '本文')
    if (offset === 1) assert.notEqual(paragraphs[0].key, paragraphs[1].key)
    history(undo)
    assert.deepEqual(read(), body(9, [paragraph]))
    history(redo)
    assert.deepEqual(read()['doc-root'].children, blocks)
  }
})

test('changing inline placement and settings is a single undoable operation with retained image and paragraph keys', () => {
  const initial = { ...paragraph, children: [
    { type: 'text', key: 'left', text: '前' }, inlineImage, { type: 'text', key: 'right', text: '後' },
  ] } satisfies Block
  const { view, selectImage, run, read, history } = editor(body(9, [initial]))
  selectImage()
  const original = view.state.selection
  const updated = { ...settings, alt: '新しい Alt' }
  assert.ok(run(changeSelectedImage(updated, 'block')))
  const blocks = read()['doc-root'].children
  assert.deepEqual(blocks.map(block => block.type), ['paragraph', 'image', 'paragraph'])
  assert.deepEqual(blocks[1], { ...image, ...updated })
  assert.equal(blocks[0].type === 'paragraph' && blocks[0].key, paragraph.key)
  assert.ok(selectedImage(view.state))
  assert.equal(undoDepth(view.state), 1)
  history(undo)
  assert.deepEqual(read(), body(9, [initial]))
  assert.ok(view.state.selection.eq(original))
  history(redo)
  assert.deepEqual(read()['doc-root'].children, blocks)
  selectImage()
  assert.ok(run(changeImagePlacement('inline')))
  const converted = read()['doc-root'].children
  assert.deepEqual(converted, [
    { ...initial, children: [initial.children[0], { ...inlineImage, ...updated }] }, blocks[2],
  ])
  assert.ok(run(replaceSelectedImage(replacementKey)))
  assert.equal(selectedImage(view.state)?.node.type, schema.nodes.inline_image)
  assert.equal(selectedImage(view.state)?.node.attrs.key, image.key)
  assert.equal(selectedImage(view.state)?.node.attrs.image_key, replacementKey)
  history(undo)
  assert.deepEqual(read()['doc-root'].children, converted)
  history(undo)
  assert.deepEqual(read()['doc-root'].children, blocks)
})

test('block to inline conversion prefers the previous paragraph, then the next, then a new paragraph', () => {
  for (const children of [[image, paragraph], [paragraph, image], [image]]) {
    const { view, selectImage, run, read, history } = editor(body(9, children))
    selectImage()
    assert.ok(run(changeImagePlacement('inline')))
    const [p] = read()['doc-root'].children
    assert.ok(p.type === 'paragraph' && p.key)
    if (children.length === 2) assert.equal(p.key, paragraph.key)
    assert.deepEqual(p.children, children.length === 1 ? [inlineImage] :
      children[0] === image ? [inlineImage, ...paragraph.children] : [...paragraph.children, inlineImage])
    assert.equal(selectedImage(view.state)?.node.attrs.key, image.key)
    history(undo)
    assert.deepEqual(read(), body(9, children))
    history(redo)
    assert.deepEqual(read()['doc-root'].children, [p])
  }
})

test('an image in a cell cannot be converted to a block', () => {
  const { view, selectImage, run, read } = editor(cellBody(inlineImage))
  selectImage()
  const before = view.state
  assert.equal(changeImagePlacement('block')(before), false)
  assert.equal(run(changeSelectedImage({ ...settings, alt: '別名' }, 'block')), false)
  assert.equal(view.state, before)
  assert.ok(run(changeSelectedImage({ ...settings, alt: '別名' })))
  assert.equal(selectedImage(view.state)?.node.attrs.alt, '別名')
  assert.ok(run(replaceSelectedImage(replacementKey)))
  assert.deepEqual(read(), cellBody({ ...inlineImage, alt: '別名', image_key: replacementKey }))
})

test('an inline image is inserted in a paragraph at a block boundary or after a heading, code or caption', () => {
  const captionTable: Block = {
    type: 'table', header: { metadata: { key: 'table', display_name: '表題' }, settings: {} },
    body: { rows: [] },
  }
  for (const [children, cursorType] of [
    [[], 'root_heading'],
    [[{ type: 'code_block', key: 'code', language: 'markdown', text: 'code' }], 'code_block'],
    [[captionTable], 'caption'],
    [[image], 'gap'],
  ] as [Block[], string][]) {
    const { view, run, read, history } = editor(body(9, children))
    if (cursorType === 'gap') {
      const end = view.state.doc.child(0).nodeSize - 1
      view.dispatch(view.state.tr.setSelection(new GapCursor(view.state.doc.resolve(end))))
    } else {
      view.state.doc.descendants((node, pos) => {
        if (node.type.name === cursorType) view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, pos + 1)))
      })
    }
    assert.ok(canInsertImage(view.state))
    assert.ok(run(insertImage(settings)))
    const result = read()['doc-root'].children
    assert.deepEqual(result.slice(0, children.length), children)
    const p = result.at(-1)
    assert.ok(p?.type === 'paragraph' && p.key)
    assert.deepEqual(p.children.map(node => node.type), ['inline_image'])
    assert.ok(view.state.selection instanceof TextSelection)
    assert.equal(view.state.selection.$head.parent.attrs.key, p.key)
    assert.equal(view.state.selection.$head.parentOffset, 1)
    history(undo)
    assert.deepEqual(read(), body(9, children))
  }
})

test('multi-block, multi-cell and ruby-midpoint selections reject both placements without editing', () => {
  const rubyParagraph: Block = { type: 'paragraph', key: 'ruby-p', children: [
    { type: 'ruby', key: 'ruby', reading: 'ほんぶん', children: [{ type: 'text', key: 'ruby-text', text: '本文' }] },
  ] }
  const table: Block = {
    type: 'table', header: { metadata: { key: 'table' }, settings: {} }, body: { rows: [
      { type: 'table_row', key: 'row', cols: [
        { type: 'table_cell', key: 'cell1', children: [] },
        { type: 'table_cell', key: 'cell2', children: [] },
      ] },
    ] },
  }
  for (const children of [
    [paragraph, { ...paragraph, key: 'second-p', children: [{ type: 'text', key: 'second-text', text: '追記' }] }],
    [table],
    [rubyParagraph],
  ] satisfies Block[][]) {
    const { view, run } = editor(body(9, children))
    const starts: number[] = []
    view.state.doc.descendants((node, pos) => {
      if (node.type === schema.nodes.paragraph || node.type === schema.nodes.table_cell) starts.push(pos + 1)
    })
    const [first, second] = starts
    const { doc } = view.state
    const selection = children[0].type === 'table'
      ? TableRangeSelection.between(doc.resolve(first), doc.resolve(second))!
      : second ? TextSelection.create(doc, first, second) : TextSelection.create(doc, first + 1)
    view.dispatch(view.state.tr.setSelection(selection))
    const before = view.state
    for (const placement of ['inline', 'block'] as const) {
      assert.equal(canInsertImage(before, placement), false)
      assert.equal(run(insertImage(settings, placement)), false)
      assert.equal(view.state, before)
    }
  }
})

test('an inline image menu inside a cell selects the image and retains table commands and deletion confirmation', t => {
  const emptyImage = { ...inlineImage, alt: '', element_description: '' }
  const { view, read } = editor(cellBody(emptyImage))
  const positions: Record<string, number> = {}
  view.state.doc.descendants((node, pos) => { positions[node.type.name] = pos })
  const doc = view.state.doc
  view.dispatch(view.state.tr.setSelection(TextSelection.create(doc, positions.table_cell + 1)))
  const dom = { pos: positions.table, childNodes: [] as unknown[] }
  const table = { pos: positions.table, parentElement: dom, parentNode: dom, matches: (s: string) => s.includes('.reader-table') }
  const cell = { pos: positions.inline_image, parentElement: table, parentNode: table, childNodes: [] as unknown[],
    matches: (s: string) => s === 'td, th' }
  const wrapper = { parentElement: cell, parentNode: cell, matches: (s: string) => s.includes('.editor-inline-image') }
  dom.childNodes.push(table)
  cell.childNodes.push(wrapper)
  const element = {
    parentElement: wrapper, matches: () => false, closest(s: string) {
      return wrapper.matches(s) ? wrapper : cell.matches(s) ? cell : table.matches(s) ? table : null
    },
  } as unknown as Element
  const mounted = Object.assign(view, { dom, posAtDOM: (parent: { pos: number }) => parent.pos })
  const clipboard = new EditorClipboard(mounted, tableAxisActions, () => {})
  const requests: ImageRequest[] = []
  const confirmed: string[] = []
  t.after(registerEditorMenu(mounted, tableAxisActions, clipboard, target => confirmed.push(target.node.type.name),
    undefined, undefined, request => requests.push(request), () => {}))
  const hit = { element, x: 1, y: 1, keyboard: false }
  const target = editorTarget(mounted, hit, tableAxisActions)!
  assert.ok(selectedImage(target.state))
  assert.equal(target.cell?.cellKey, 'cell')
  assert.equal(view.state.selection instanceof TextSelection, true)
  const items = resolveMenu(hit)
  view.dispatch(view.state.tr.setSelection(target.state.selection))
  for (const label of ['行の操作', '列の操作', '表の詳細設定', '画像の設定', '画像を差し替え', '画像を削除', '表を削除']) {
    assert.ok(items.some(item => item.kind !== 'separator' && item.label === label), label)
  }
  assert.equal(items.some(item => item.kind === 'action' && item.id === 'cell-paragraph-split'), false)
  const placement = items.find(item => item.kind === 'action' && item.label === 'ブロック画像にする')
  assert.ok(placement?.kind === 'action' && placement.disabled)
  const settingsItem = items.find(item => item.kind === 'action' && item.id === 'image-settings')
  assert.ok(settingsItem?.kind === 'action' && !settingsItem.disabled)
  settingsItem.run()
  assert.equal(requests[0].action, 'settings')
  assert.ok(selectedImage(requests[0].state))
  const deleteTable = items.find(item => item.kind === 'action' && item.id === 'delete-block')
  assert.ok(deleteTable?.kind === 'action')
  deleteTable.run()
  assert.deepEqual(confirmed, ['table'])
  assert.deepEqual(read(), cellBody(emptyImage))
  const deleteImage = items.find(item => item.kind === 'action' && item.id === 'delete-image')
  assert.ok(deleteImage?.kind === 'action')
  deleteImage.run()
  assert.deepEqual(read(), cellBody())
})

test('block insertion in an empty paragraph and block conversion of the only inline image leave just the image', () => {
  for (const children of [[], [inlineImage]]) {
    const initial: Block = { type: 'paragraph', key: 'empty-or-image', children }
    const { view, selectImage, run, read, history } = editor(body(9, [initial]))
    if (children.length) {
      selectImage()
      assert.ok(run(changeImagePlacement('block')))
      assert.deepEqual(read()['doc-root'].children, [image])
    } else {
      const start = 2 + view.state.doc.child(0).child(0).nodeSize
      view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, start)))
      assert.ok(run(insertImage(settings, 'block')))
      const [block] = read()['doc-root'].children
      assert.ok(block.type === 'image')
      assert.deepEqual(block, { ...image, key: block.key })
      assert.equal(read()['doc-root'].children.length, 1)
    }
    history(undo)
    assert.deepEqual(read(), body(9, [initial]))
  }
})
