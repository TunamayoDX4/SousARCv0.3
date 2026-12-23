import { isRegion, ownsOutput } from './functionRegion.ts'
import { closeHistory } from 'prosemirror-history'
import { Slice, type Node as PMNode, type NodeType, type ResolvedPos } from 'prosemirror-model'
import { Plugin, PluginKey, TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state'
import { ReplaceAroundStep } from 'prosemirror-transform'
import { Decoration, DecorationSet, type EditorView, type NodeViewConstructor } from 'prosemirror-view'
import { readAnchor } from '../reader/documentLink.ts'
import type { AnchorRequest } from '../reader/tabs.ts'
import { boxLabels } from '../reader/types.ts'
import { afterBlock } from './blockPosition.ts'
import { validLabel, type FrameOptions } from './formatTypes.ts'
import { frameDOMAttributes, frameTitle } from './frameSpecs.ts'
import { newKey } from './schema.ts'

export { frameSpecs } from './frameSpecs.ts'

function validOptions(options: FrameOptions) {
  return (options.title === null || options.title === '' || validLabel(options.title)) &&
    (options.type === 'collapse' ? typeof options.default_close === 'boolean' : Object.hasOwn(boxLabels, options.kind))
}

function frameAttrs(options: FrameOptions) {
  const { type, title, ...attrs } = options
  return { ...attrs, title: title || null }
}

function insertAt($pos: ResolvedPos, type: NodeType): number | null {
  const index = $pos.index()
  if (!$pos.parent.isTextblock && $pos.parent.canReplaceWith(index, index, type)) return $pos.pos
  for (let depth = $pos.depth; depth > 0; depth--) {
    const parent = $pos.node(depth - 1)
    const index = $pos.indexAfter(depth - 1)
    if (parent.canReplaceWith(index, index, type)) return $pos.after(depth)
  }
  return null
}

const frameEdit = new PluginKey('frameEdit')

function finishEdit(tr: Transaction) {
  return closeHistory(tr).setMeta(frameEdit, true).scrollIntoView()
}

export function insertFrame(options: FrameOptions): Command {
  return (state, dispatch) => {
    const type = state.schema.nodes[options.type]
    if (!type || !validOptions(options)) return false
    const { selection } = state
    const { $from, $to } = selection
    const paragraph = state.schema.nodes.paragraph
    if (selection.empty) {
      const pos = insertAt($from, type)
      if (pos === null) return false
      if (dispatch) {
        const tr = state.tr.insert(pos, type.create({ ...frameAttrs(options), key: newKey() },
          paragraph.create({ key: newKey() })))
        dispatch(finishEdit(tr.setSelection(TextSelection.create(tr.doc, pos + 2))))
      }
      return true
    }

    if (!(selection instanceof TextSelection) || $from.parent.type !== paragraph || $to.parent.type !== paragraph ||
        $from.depth !== $to.depth || $from.sharedDepth($to.pos) < $from.depth - 1) return false
    const range = $from.blockRange($to)
    if (!range || !range.parent.canReplaceWith(range.startIndex, range.endIndex, type) ||
        !range.parent.children.slice(range.startIndex, range.endIndex).every(node => node.type === paragraph)) return false
    dispatch?.(finishEdit(state.tr.wrap(range, [{ type, attrs: { ...frameAttrs(options), key: newKey() } }])))
    return true
  }
}

export function updateFrame(pos: number, options: FrameOptions | null): Command {
  return (state, dispatch) => {
    if (!Number.isInteger(pos) || pos < 0 || pos >= state.doc.content.size) return false
    const node = state.doc.nodeAt(pos)
    if (!node || (node.type.name !== 'collapse' && node.type.name !== 'box')) return false
    const end = pos + node.nodeSize
    const $pos = state.doc.resolve(pos)
    const index = $pos.index()
    if (!options) {
      if (!$pos.parent.canReplace(index, index + 1, node.content)) return false
      dispatch?.(finishEdit(state.tr.step(new ReplaceAroundStep(pos, end, pos + 1, end - 1, Slice.empty, 0, true))))
      return true
    }
    const type = state.schema.nodes[options.type]
    if (!type || !validOptions(options) || !type.validContent(node.content) ||
        !$pos.parent.canReplaceWith(index, index + 1, type)) return false
    if (dispatch) {
      const attrs = frameAttrs(options)
      const tr = state.tr
      if (type !== node.type) tr.setNodeMarkup(pos, type, { ...attrs, key: node.attrs.key })
      else for (const [name, value] of Object.entries(attrs)) {
        if (node.attrs[name] !== value) tr.setNodeAttribute(pos, name, value)
      }
      if (tr.docChanged) dispatch(finishEdit(tr))
    }
    return true
  }
}

function isSection(node: PMNode) {
  return node.type.name === 'section' || node.type.name === 'root_section'
}

function canFold(node: PMNode) {
  return node.type.name === 'collapse' || (isSection(node) && node.childCount > 1)
}

function foldState(doc: PMNode, closed: Set<number>) {
  const decorations: Decoration[] = []
  doc.descendants((node, pos) => {
    if (node.isTextblock || node.type.name === 'table') return false
    if (!canFold(node)) return true
    const folded = closed.has(pos)
    if (folded && isSection(node)) {
      decorations.push(Decoration.node(pos, pos + node.nodeSize, { 'data-editor-folded': 'true' }))
    }
    if (isSection(node)) {
      // Keep the control outside the editable heading, including when the whole
      // textblock is selected for replacement or copied to the clipboard.
      const title = node.firstChild!.textContent
      decorations.push(Decoration.widget(pos + 1, (view, getPos) => {
        const button = toggleButton(view.dom.ownerDocument, () => {
          const at = getPos()
          if (at !== undefined) toggleFold(view, at - 1)
        })
        // Keep the native Tab path through the editor. Shift+F10 on the
        // heading exposes this action to keyboard users.
        button.tabIndex = -1
        const label = folded ? '見出しを開く' : '見出しを折りたたむ'
        button.setAttribute('aria-expanded', String(!folded))
        button.setAttribute('aria-label', title ? `${label} (${title})` : label)
        return button
      }, { key: `heading-${folded}-${title}`, folded, stopEvent: () => true }))
    } else if (folded) {
      decorations.push(Decoration.node(pos, pos + node.nodeSize, {}, { folded }))
    }
    return true
  })
  return { closed, decorations: DecorationSet.create(doc, decorations) }
}

const frameKey = new PluginKey<ReturnType<typeof foldState>>('frames')

function applyFoldState(tr: Transaction, before: ReturnType<typeof foldState>) {
  const requested = tr.getMeta(frameKey) as Set<number> | undefined
  if (!tr.docChanged && !tr.selectionSet && !requested) return before
  const closed = new Set<number>()
  for (const pos of requested ?? before.closed) {
    const mapped = tr.mapping.mapResult(pos, 1)
    const node = tr.doc.nodeAt(mapped.pos)
    if (!mapped.deleted && node && canFold(node) && node.type === tr.before.nodeAt(pos)?.type) closed.add(mapped.pos)
  }
  // Undo, cursor movement or an edit in a heading can place the selection inside a fold.
  // Open those ancestors before ProseMirror positions the DOM selection.
  for (const $pos of [tr.selection.$anchor, tr.selection.$head]) {
    for (let depth = 1; depth <= $pos.depth; depth++) {
      const pos = $pos.before(depth)
      if (closed.has(pos) && inFoldedBody($pos, pos, $pos.node(depth))) closed.delete(pos)
    }
  }
  if (!tr.docChanged && closed.size === before.closed.size && [...closed].every(pos => before.closed.has(pos))) return before
  return foldState(tr.doc, closed)
}

function inFoldedBody($pos: ResolvedPos, pos: number, node: PMNode) {
  const offset = $pos.pos - pos
  const bodyStart = isSection(node) ? 1 + node.firstChild!.nodeSize : 1
  return offset >= bodyStart && offset < node.nodeSize
}

export function toggleFold(view: EditorView, pos: number) {
  if (view.isDestroyed || view.composing) return
  const { state } = view
  const node = state.doc.nodeAt(pos)
  if (!node || !canFold(node)) return
  const closed = new Set(frameKey.getState(state)?.closed)
  const tr = state.tr
  if (!closed.delete(pos)) {
    closed.add(pos)
    if ([state.selection.$anchor, state.selection.$head].some($pos => inFoldedBody($pos, pos, node))) {
      const selection = isSection(node)
        ? TextSelection.create(state.doc, pos + node.firstChild!.nodeSize)
        : afterBlock(state.doc, pos + node.nodeSize)
      if (selection) tr.setSelection(selection)
    }
  }
  view.dispatch(tr.setMeta(frameKey, closed).setMeta('addToHistory', false))
}

function toggleButton(doc: Document, action: () => void) {
  const button = doc.createElement('button')
  button.type = 'button'
  button.className = 'editor-frame-toggle'
  button.contentEditable = 'false'
  button.addEventListener('mousedown', event => { if (event.button === 0) event.preventDefault() })
  button.addEventListener('click', action)
  return button
}

const frameView: NodeViewConstructor = (node, view, getPos, decorations) => {
  const doc = view.dom.ownerDocument
  const dom = doc.createElement('div')
  dom.className = frameDOMAttributes(node).class
  const contentDOM = doc.createElement('div')
  contentDOM.className = 'reader-frame-body'
  const collapse = node.type.name === 'collapse'
  const title = collapse ? toggleButton(doc, () => {
    const pos = getPos()
    if (pos !== undefined) toggleFold(view, pos)
  }) : doc.createElement('div')
  title.classList.add('reader-frame-title')
  title.contentEditable = 'false'
  dom.append(title, contentDOM)

  function update(current: PMNode, decorations: readonly Decoration[]) {
    for (const [name, value] of Object.entries(frameDOMAttributes(current))) {
      if (name === 'class') continue
      if (value == null) dom.removeAttribute(name)
      else dom.setAttribute(name, value)
    }
    const label = frameTitle(current)
    if (title.textContent !== label) title.textContent = label
    title.hidden = !label
    if (collapse) {
      const folded = decorations.some(decoration => decoration.spec.folded)
      title.setAttribute('aria-expanded', String(!folded))
      contentDOM.hidden = folded
    }
    return true
  }
  update(node, decorations)
  return {
    dom, contentDOM, update,
    stopEvent: event => title.contains(event.target as Node),
    ignoreMutation: mutation => mutation.type !== 'selection' &&
      (mutation.target === dom || title.contains(mutation.target) ||
        (mutation.type === 'attributes' && mutation.target === contentDOM)),
  }
}

export const framePlugin = new Plugin({
  key: frameKey,
  state: {
    init: (_, state) => foldState(state.doc, new Set()),
    apply: applyFoldState,
  },
  appendTransaction(transactions, _before, state) {
    return transactions.some(tr => tr.getMeta(frameEdit)) ? closeHistory(state.tr) : undefined
  },
  props: {
    decorations: state => frameKey.getState(state)?.decorations,
    nodeViews: { collapse: frameView, box: frameView },
  },
})

export function atFoldedHeadingEnd(state: EditorState) {
  const cursor = state.selection instanceof TextSelection && state.selection.$cursor
  if (!cursor || cursor.depth < 2 || cursor.parentOffset !== cursor.parent.content.size) return false
  const type = cursor.parent.type.name
  return (type === 'heading' || type === 'root_heading') &&
    frameKey.getState(state)?.closed.has(cursor.before(-1)) === true
}

function matchesAnchor(node: PMNode, anchor: string, kind: AnchorRequest['target']) {
  const type = node.type.name
  if (kind === 'source' && (ownsOutput(node, anchor) || (isRegion(node) && node.attrs.key === anchor))) return true
  if (kind === 'insertion') {
    return (type === 'block_reference' || type === 'inline_reference') && node.attrs.key === anchor
  }
  if (isSection(node) || type === 'table') return node.attrs.anchor === anchor
  return kind === 'source' && ['paragraph', 'table_header', 'table_cell'].includes(type) && node.attrs.key === anchor
}

export function revealEditorAnchor(view: EditorView, anchor: string, bodySearch = false, kind?: AnchorRequest['target']) {
  if (!readAnchor('#' + anchor) || view.isDestroyed) return
  const { state } = view
  const folded = frameKey.getState(state)?.closed
  let target: number | undefined
  state.doc.descendants((node, pos) => {
    if (target !== undefined) return false
    if (matchesAnchor(node, anchor, kind)) {
      target = pos
      return false
    }
    return true
  })
  if (target === undefined || !folded?.size) return target
  const $pos = state.doc.resolve(target)
  const closed = new Set(folded)
  for (let depth = 1; depth <= $pos.depth; depth++) closed.delete($pos.before(depth))
  if (bodySearch) {
    const start = target
    const section = state.doc.nodeAt(start)!
    if (isSection(section)) {
      closed.delete(start)
      section.descendants((child, offset) => {
        if (isSection(child) || child.isTextblock || child.type.name === 'table') return false
        closed.delete(start + 1 + offset)
        return true
      })
    }
  }
  if (closed.size !== folded.size) view.dispatch(state.tr.setMeta(frameKey, closed).setMeta('addToHistory', false))
  return target
}
