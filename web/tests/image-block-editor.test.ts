import assert from 'node:assert/strict'
import { test } from 'node:test'
import { GapCursor } from 'prosemirror-gapcursor'
import { redo, undo, undoDepth } from 'prosemirror-history'
import { NodeSelection, TextSelection, type Command, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { blockCursorPlugin } from '../src/editor/blockCursor.ts'
import { dispatchBlockChange } from '../src/editor/blockDeletion.ts'
import { EditorClipboard, sameClipboardTarget } from '../src/editor/editorClipboard.ts'
import { editorInputPlugin } from '../src/editor/editorInput.ts'
import { editorTarget, registerEditorMenu } from '../src/editor/editorMenuTarget.ts'
import { canInsertImage, changeSelectedImage, insertImage, replaceSelectedImage, selectedImage,
  type ImageRequest } from '../src/editor/imageActions.ts'
import { imageBlockView } from '../src/editor/imageBlock.ts'
import { defaultImageSettings, imageTextIssue, parseClipboardImage, validImageThumbnail,
  validThumbnailDimension } from '../src/editor/imageSettings.ts'
import { identityPlugin } from '../src/editor/identity.ts'
import { schema } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { tableAxisActions } from '../src/editor/tableAxis.ts'
import { toolbarTabs } from '../src/editor/toolbarConfig.ts'
import { toolbarCommands } from '../src/editor/toolbarCommands.ts'
import { imageDeletedEvent, imageUrl, type AccountImage, type ImageSettings } from '../src/images/types.ts'
import { resolveMenu } from '../src/reader/menuStack.ts'
import type { BlockNode, EditableBody, TableCellBlock } from '../src/reader/types.ts'

type Block = BlockNode<true>
const assetKey = '019b2a41-72c4-7000-8000-123456789abc'
const replacementKey = '019b2a41-72c4-7000-8000-123456789abd'
const settings: ImageSettings = {
  image_key: assetKey, viewer_enabled: true, alt: '代替テキスト', element_description: '画像の説明',
  thumbnail: { width: '320px', height: '20em' },
}
const image: Extract<Block, { type: 'image' }> = { type: 'image', key: 'first', ...settings }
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
      if (node.type === schema.nodes.image && node.attrs.key === key) found = pos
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
  view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, first + 2)))
  const before = view.state.selection
  assert.ok(canInsertImage(view.state))
  assert.ok(run(insertImage(settings)))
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
  const createView = () => imageBlockView(node, view, () => 0, [], null as never)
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
  assert.ok(second.update!(schema.nodes.image.create({ ...settings, alt: '新しい代替テキスト' }), [], null as never))
  assert.equal(secondFallback.textContent, '新しい代替テキスト')
  assert.equal(second.update!(schema.nodes.image.create({ ...settings, image_key: replacementKey }), [], null as never), false)
  first.destroy!()
  second.destroy!()
  const restored = createView()
  const [restoredImg, restoredFallback] = (restored.dom as unknown as ElementStub).children
  assert.equal(restoredImg.src, '')
  assert.equal(restoredFallback.hidden, false)
  assert.equal(restoredFallback.textContent, settings.alt)
  restored.destroy!()
})

function cellBody(...children: TableCellBlock<true>[]): EditableBody {
  return body(9, [{ type: 'table', header: { metadata: { key: 'table' }, settings: {} },
    body: { rows: [{ type: 'table_row', key: 'row', cols: [{ type: 'table_cell', key: 'cell', children }] }] },
  }])
}

test('inserting an image in a cell splits text or replaces its empty paragraph, with undo and redo', () => {
  for (const content of [paragraph, { type: 'paragraph', key: 'empty', children: [] }] satisfies TableCellBlock<true>[]) {
    const { view, run, read, history } = editor(cellBody(content))
    let pos = -1
    view.state.doc.descendants((node, at) => { if (node.type === schema.nodes.paragraph) pos = at })
    const offset = content.children.length ? 1 : 0
    view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, pos + 1 + offset)))
    assert.ok(canInsertImage(view.state))
    const original = read()
    assert.ok(run(insertImage(settings)))
    const inserted = read()
    const table = inserted['doc-root'].children[0]
    assert.ok(table.type === 'table')
    const cell = table.body.rows[0].cols[0]
    assert.ok(cell.type === 'table_cell')
    assert.deepEqual(cell.children.map(block => block.type), offset ? ['paragraph', 'image', 'paragraph'] : ['image'])
    if (offset) {
      const [left, , right] = cell.children
      assert.ok(left.type === 'paragraph' && right.type === 'paragraph')
      assert.deepEqual(left.children, [{ ...paragraph.children[0], text: '本' }])
      assert.equal(left.key, content.key)
      assert.equal(right.children[0].type === 'text' && right.children[0].text, '文')
      assert.notEqual(left.key, right.key)
      assert.notEqual(left.children[0].key, right.children[0].key)
      assert.equal(view.state.selection.$head.parent.attrs.key, right.key)
    } else assert.ok(view.state.selection instanceof GapCursor)
    view.state.doc.check()
    history(undo)
    assert.deepEqual(read(), original)
    history(redo)
    assert.deepEqual(read(), inserted)
    view.state.doc.check()
  }
})

test('deleting the only image of a cell leaves a keyed empty paragraph and undo restores the image', () => {
  for (const key of ['Delete', 'Backspace']) {
    const { view, selectImage, read, history } = editor(cellBody(image))
    selectImage()
    const original = read()
    const selected = view.state.selection
    assert.ok(input(view, key))
    const table = read()['doc-root'].children[0]
    assert.ok(table.type === 'table')
    const cell = table.body.rows[0].cols[0]
    assert.ok(cell.type === 'table_cell')
    assert.equal(cell.children.length, 1)
    assert.equal(cell.children[0].type, 'paragraph')
    assert.ok(cell.children[0].key)
    assert.ok(view.state.selection instanceof TextSelection)
    assert.equal(view.state.selection.$head.parent.content.size, 0)
    view.state.doc.check()
    history(undo)
    assert.deepEqual(read(), original)
    assert.ok(view.state.selection.eq(selected))
    history(redo)
    view.state.doc.check()
  }
})

test('typing at the trailing gap of an image-only cell creates a paragraph in that cell', () => {
  const { view, selectImage } = editor(cellBody(image))
  selectImage()
  view.dispatch(view.state.tr.setSelection(new GapCursor(view.state.doc.resolve(view.state.selection.to))))
  const event = Object.assign(new Event('beforeinput', { cancelable: true }), {
    inputType: 'insertText', data: '本文',
  }) as InputEvent
  assert.ok(blockCursorPlugin.props.handleDOMEvents!.beforeinput!.call(blockCursorPlugin, view, event))
  assert.ok(event.defaultPrevented)
  assert.equal(view.state.selection.$head.parent.textContent, '本文')
  assert.deepEqual(view.state.selection.$head.node(-1).children.map(block => block.type.name), ['image', 'paragraph'])
  view.state.doc.check()
})
