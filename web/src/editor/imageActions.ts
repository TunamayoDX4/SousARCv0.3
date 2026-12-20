import { GapCursor } from 'prosemirror-gapcursor'
import { closeHistory } from 'prosemirror-history'
import type { Node as PMNode } from 'prosemirror-model'
import { NodeSelection, TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state'
import type { ImageSettings } from '../images/types.ts'
import { afterBlock } from './blockPosition.ts'
import { insertBlock } from './commands.ts'
import { readImageSettings } from './imageBlock.ts'
import { schema } from './schema.ts'
import { isCell } from './tableModel.ts'

const n = schema.nodes

export type ImagePlacement = 'inline' | 'block'
export type ImageAction = 'insert' | 'settings' | 'replace'
export type ImageRequest = { state: EditorState; action: ImageAction }
export type OpenImage = (request: ImageRequest) => void

export function isImage(node: PMNode) {
  return node.type === n.image || node.type === n.inline_image
}

export function selectedImage(state: EditorState) {
  const { selection } = state
  return selection instanceof NodeSelection && isImage(selection.node) ? selection : null
}

export function imagePlacement(node: PMNode): ImagePlacement {
  return node.type === n.inline_image ? 'inline' : 'block'
}

export function canInsertImage(state: EditorState, placement: ImagePlacement = 'inline') {
  return insertImage({ image_key: '', viewer_enabled: true, alt: '', element_description: '' }, placement)(state)
}

function inRuby(state: EditorState, pos: number) {
  const { nodeBefore, nodeAfter } = state.doc.resolve(pos)
  const before = nodeBefore && schema.marks.ruby.isInSet(nodeBefore.marks)
  const after = nodeAfter && schema.marks.ruby.isInSet(nodeAfter.marks)
  return !!before && !!after && before.eq(after)
}

// The first surviving paragraph keeps its identity, including when the image
// occupies the start of the paragraph. Only split when both sides have content.
function splitForBlock(tr: Transaction, from: number, to: number, node: PMNode) {
  const start = tr.doc.resolve(from)
  const { parent, parentOffset } = start
  const hasLeft = parentOffset > 0
  const hasRight = tr.doc.resolve(to).parentOffset < parent.content.size
  const before = start.before(), after = start.after()
  if (!hasLeft && !hasRight) {
    tr.replaceWith(before, after, node)
    return before
  }
  if (from !== to) tr.delete(from, to)
  if (!hasLeft) {
    tr.insert(before, node)
    return before
  }
  if (!hasRight) {
    const pos = tr.doc.resolve(from).after()
    tr.insert(pos, node)
    return pos
  }
  tr.split(from, 1, [{ type: n.paragraph }])
  tr.insert(from + 1, node)
  return from + 1
}

export function insertImage(settings: ImageSettings, placement: ImagePlacement = 'inline'): Command {
  const node = (placement === 'inline' ? n.inline_image : n.image).create(settings)
  return (state, dispatch, view) => {
    const { selection } = state
    if (!(selection instanceof TextSelection || selection instanceof NodeSelection || selection instanceof GapCursor)) return false
    if (selection instanceof TextSelection && !selection.$anchor.sameParent(selection.$head)) return false
    const pos = selection.head
    const point = state.doc.resolve(pos)
    if (point.parent.type === n.function_cell || inRuby(state, pos)) return false
    const cell = isCell(point.parent)
    if (cell || point.parent.type === n.paragraph) {
      if (placement === 'block' && cell) return false
      if (dispatch) {
        const tr = state.tr
        if (placement === 'inline') {
          tr.insert(pos, node)
          tr.setSelection(TextSelection.create(tr.doc, pos + node.nodeSize))
        } else {
          const at = splitForBlock(tr, pos, pos, node)
          const next = afterBlock(tr.doc, at + node.nodeSize)
          if (next) tr.setSelection(next)
        }
        dispatch(closeHistory(tr).scrollIntoView())
      }
      return true
    }
    // Use the existing block boundary for headings, code, captions and gaps.
    if (placement === 'block') return insertBlock(node)(state, dispatch, view)
    return insertBlock(n.paragraph.create(null, node))(state, dispatch && (tr => {
      tr.setSelection(TextSelection.create(tr.doc, tr.selection.$head.end()))
      dispatch(tr)
    }), view)
  }
}

export function changeSelectedImage(settings: ImageSettings, placement?: ImagePlacement): Command {
  return (state, dispatch) => {
    const selection = selectedImage(state)
    if (!selection) return false
    const { from, to, node, $from } = selection
    const targetPlacement = placement ?? imagePlacement(node)
    const next = (targetPlacement === 'inline' ? n.inline_image : n.image).create({ key: node.attrs.key, ...settings })
    if (next.type !== node.type) {
      if (targetPlacement === 'block' && $from.parent.type !== n.paragraph) return false
      if (!dispatch) return true
      const tr = state.tr
      let pos: number
      if (targetPlacement === 'block') {
        pos = splitForBlock(tr, from, to, next)
      } else {
        const before = $from.nodeBefore, after = selection.$to.nodeAfter
        if (before?.type === n.paragraph) {
          tr.delete(from, to).insert(from - 1, next)
          pos = from - 1
        } else if (after?.type === n.paragraph) {
          tr.delete(from, to).insert(from + 1, next)
          pos = from + 1
        } else {
          tr.replaceWith(from, to, n.paragraph.create(null, next))
          pos = from + 1
        }
      }
      dispatch(closeHistory(tr.setSelection(NodeSelection.create(tr.doc, pos))).scrollIntoView())
    } else if (dispatch && !node.sameMarkup(next)) {
      // Attribute steps keep the node selection and its history bookmark at the same position.
      const tr = state.tr
      for (const [name, value] of Object.entries(next.attrs)) {
        if (value !== node.attrs[name]) tr.setNodeAttribute(from, name, value)
      }
      dispatch(closeHistory(tr))
    }
    return true
  }
}

export function changeImagePlacement(placement: ImagePlacement): Command {
  return (state, dispatch) => {
    const selection = selectedImage(state)
    return !!selection && changeSelectedImage(readImageSettings(selection.node.attrs), placement)(state, dispatch)
  }
}

export function replaceSelectedImage(key: string): Command {
  return (state, dispatch) => {
    const selection = selectedImage(state)
    return !!selection && changeSelectedImage({ ...readImageSettings(selection.node.attrs), image_key: key })(state, dispatch)
  }
}
