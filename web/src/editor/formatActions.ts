import type { EditorState } from 'prosemirror-state'
import { insertFrame } from './blockFrames.ts'
import { rubySelection, colorSelection } from './inlineFormats.ts'
import type { ColorName, FrameOptions } from './formatTypes.ts'

export type Format = FrameOptions['type'] | 'ruby' | ColorName
export type FormatRequest = { state: EditorState; format: Format; pos?: number }
export type OpenFormat = (request: FormatRequest) => void

export function formatStatus(state: EditorState, format: Format): {
  enabled: boolean; pressed?: boolean | 'mixed'; swatch?: string
} {
  switch (format) {
    case 'box': return { enabled: insertFrame({ type: format, kind: 'plain', title: null })(state) }
    case 'collapse': return { enabled: insertFrame({ type: format, default_close: true, title: null })(state) }
    case 'ruby': {
      const ruby = rubySelection(state)
      return { enabled: !!ruby, pressed: !!ruby?.reading }
    }
    default: {
      const value = colorSelection(state, format)
      return { enabled: value !== undefined, pressed: value === 'mixed' ? 'mixed' : !!value, swatch: value ?? undefined }
    }
  }
}
