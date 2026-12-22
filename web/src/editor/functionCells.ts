import { closeHistory } from 'prosemirror-history'
import type { Command, EditorState } from 'prosemirror-state'
import { textWithBreaks } from './adapter.ts'
import { singleCell } from './cellParagraph.ts'
import { newKey, schema } from './schema.ts'
import { cellStartSelection } from './tableCellContent.ts'
import { tableIndex } from './tableModel.ts'

const n = schema.nodes

/** Header cells, captions, table selections and multi-cell ranges have no formula target. */
export function functionTarget(state: EditorState) {
  const hit = singleCell(state.selection)
  if (!hit || hit.slot.cell.type === n.table_header) return null
  const cell = hit.slot.cell
  const at = hit.pos + tableIndex(hit.node).offsets.get(hit.slot)!
  const source: string | undefined = cell.attrs.formula?.source
  return { state, at, cell, source, tableKey: hit.node.attrs.anchor as string, slot: hit.slot }
}

export type FunctionRequest = NonNullable<ReturnType<typeof functionTarget>>

/** Called only after previewing the exact source against this document in the worker. */
export function applyFunction(source: string, languageVersion: 1 | 2 | 3 | 4 = 1): Command {
  return (state, dispatch) => {
    const target = functionTarget(state)
    if (!target || !source.trim() || source === target.source) return false
    if (dispatch) {
      const { cell, at } = target
      const updated = n.function_cell.create({ ...cell.attrs, formula: { language_version: languageVersion, source } },
        n.function_value.create())
      const tr = closeHistory(state.tr).replaceWith(at, at + cell.nodeSize, updated)
      const minimum = languageVersion === 4 ? 15 : languageVersion === 3 ? 14 : languageVersion === 2 ? 12 : 10
      if (tr.doc.attrs.version < minimum) tr.setDocAttribute('version', minimum)
      dispatch(tr.setSelection(cellStartSelection(tr.doc, at)).setMeta('ssdfTableEdit', true).scrollIntoView())
    }
    return true
  }
}

export const restoreFunctionText: Command = (state, dispatch) => {
  const target = functionTarget(state)
  if (target?.source === undefined) return false
  if (dispatch) {
    const { at, cell, source } = target
    const content = textWithBreaks(source, [schema.marks.text_key.create({ key: newKey() })])
    const tr = closeHistory(state.tr).replaceWith(at, at + cell.nodeSize, n.table_cell.create(cell.attrs, content))
    dispatch(tr.setSelection(cellStartSelection(tr.doc, at)).setMeta('ssdfTableEdit', true)
      .setMeta('ssdfFunctionReplace', true).scrollIntoView())
  }
  return true
}
