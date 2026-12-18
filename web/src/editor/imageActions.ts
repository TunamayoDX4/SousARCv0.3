import { GapCursor } from 'prosemirror-gapcursor'
import { closeHistory } from 'prosemirror-history'
import { NodeSelection, TextSelection, type Command, type EditorState } from 'prosemirror-state'
import type { ImageSettings } from '../images/types.ts'
import { afterBlock } from './blockPosition.ts'
import { singleCell } from './cellParagraph.ts'
import { insertBlock } from './commands.ts'
import { readImageSettings } from './imageBlock.ts'
import { schema } from './schema.ts'

const image = schema.nodes.image

export type ImageAction = 'insert' | 'settings' | 'replace'
export type ImageRequest = { state: EditorState; action: ImageAction }
export type OpenImage = (request: ImageRequest) => void

export function selectedImage(state: EditorState) {
  const { selection } = state
  return selection instanceof NodeSelection && selection.node.type === image ? selection : null
}

export function canInsertImage(state: EditorState) {
  return insertImage({ image_key: '', viewer_enabled: true, alt: '', element_description: '' })(state)
}

export function insertImage(settings: ImageSettings): Command {
  const node = image.create(settings)
  return (state, dispatch) => {
    const { selection } = state
    if (!singleCell(selection)) return insertBlock(node)(state, dispatch)
    if (selection instanceof TextSelection && selection.$from.parent === selection.$to.parent &&
        selection.$from.parent.type === schema.nodes.paragraph) {
      if (!dispatch) return true
      // Insertion preserves selected text and splits at the current head.
      const head = selection.$head
      const tr = state.tr
      let pos = head.before()
      if (!head.parent.content.size) {
        tr.replaceWith(pos, head.after(), node)
      } else if (head.parentOffset === 0 || head.parentOffset === head.parent.content.size) {
        if (head.parentOffset) pos = head.after()
        tr.insert(pos, node)
      } else {
        tr.split(head.pos, 1, [{ type: schema.nodes.paragraph }])
        pos = head.pos + 1
        tr.insert(pos, node)
      }
      const next = afterBlock(tr.doc, pos + node.nodeSize)
      if (next) tr.setSelection(next)
      dispatch(closeHistory(tr).scrollIntoView())
      return true
    }
    if (selection instanceof GapCursor || (selection instanceof NodeSelection && selection.node.type === image)) {
      if (dispatch) {
        const tr = state.tr.insert(selection.to, node)
        const next = afterBlock(tr.doc, selection.to + node.nodeSize)
        if (next) tr.setSelection(next)
        dispatch(closeHistory(tr).scrollIntoView())
      }
      return true
    }
    return false
  }
}

export function changeSelectedImage(settings: ImageSettings): Command {
  return (state, dispatch) => {
    const selection = selectedImage(state)
    if (!selection) return false
    const { from, node } = selection
    const next = image.create({ key: node.attrs.key, ...settings })
    if (dispatch && !node.sameMarkup(next)) {
      // Attribute steps keep the node selection and its history bookmark at the same position.
      const tr = state.tr
      for (const [name, value] of Object.entries(next.attrs)) {
        if (value !== node.attrs[name]) tr.setNodeAttribute(from, name, value)
      }
      dispatch(tr)
    }
    return true
  }
}

export function replaceSelectedImage(key: string): Command {
  return (state, dispatch) => {
    const selection = selectedImage(state)
    return !!selection && changeSelectedImage({ ...readImageSettings(selection.node.attrs), image_key: key })(state, dispatch)
  }
}
