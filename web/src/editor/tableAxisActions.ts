import type { Slice } from 'prosemirror-model'
import type { EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'

export type TableAxis = 'row' | 'column'

/** The context menu can point at a different cell from the text selection. */
export interface TableAxisTarget {
  tablePos: number
  tableAnchor: string
  cellKey: string | null
  /** Applies to empty and clipboard insertions only. Omission inserts before the selection. */
  placement?: 'before' | 'after'
}

export interface TableAxisActions {
  target(state: EditorState, pos: number): TableAxisTarget | null
  /** A cut also validates the header that the removal would promote, before writing. */
  copy(view: EditorView, target: TableAxisTarget, axis: TableAxis, forCut?: boolean): Slice | null
  remove(view: EditorView, target: TableAxisTarget, axis: TableAxis): boolean
  /** Without clipboard HTML, insert an empty line at the target. */
  insert(view: EditorView, target: TableAxisTarget, axis: TableAxis, html?: string): boolean
}
