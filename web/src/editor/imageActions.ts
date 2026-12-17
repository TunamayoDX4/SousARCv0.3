import { NodeSelection, type Command, type EditorState } from 'prosemirror-state'
import type { ImageSettings } from '../images/types.ts'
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
  return insertBlock(image.create({ image_key: '' }))(state)
}

export function insertImage(settings: ImageSettings): Command {
  return insertBlock(image.create(settings))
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
