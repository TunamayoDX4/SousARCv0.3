import { closeHistory } from 'prosemirror-history'
import type { Command, EditorState } from 'prosemirror-state'
import { validFormula } from '../functions/formulaSpec.ts'
import type { CellFormula } from '../reader/types.ts'
import { docToBody, referenceInfo, textWithBreaks } from './adapter.ts'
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
  const input: CellFormula['input'] = cell.attrs.formula?.input
  return { state, at, cell, source, input, tableKey: hit.node.attrs.anchor as string, slot: hit.slot }
}

export type FunctionRequest = NonNullable<ReturnType<typeof functionTarget>>

function changeCell({ state, cell, at }: FunctionRequest, formula: CellFormula) {
  const updated = n.function_cell.create({ ...cell.attrs, formula }, n.function_value.create())
  const tr = closeHistory(state.tr).replaceWith(at, at + cell.nodeSize, updated)
  const language = formula.language_version
  const minimum = language === 4 ? 15 : language === 3 ? 14 : language === 2 ? 12 : 10
  if (tr.doc.attrs.version < minimum) tr.setDocAttribute('version', minimum)
  return tr.setSelection(cellStartSelection(tr.doc, at)).setMeta('ssdfTableEdit', true)
}

// Supply the input through a valid temporary definition, never through
// the expression under edit. Removing an input also removes selected().
export function trialFormula(input: CellFormula['input']): CellFormula {
  return input ? { language_version: 4, source: 'selected().inner()', input } : { language_version: 1, source: '0' }
}

export function cellTrial(request: FunctionRequest, input: CellFormula['input']) {
  const tr = changeCell(request, trialFormula(input))
  if (referenceInfo(tr.doc).count > 512) return
  return docToBody(request.state.apply(tr).doc)
}

export function sameInput(a: CellFormula['input'], b: CellFormula['input']) {
  return a === b || JSON.stringify(a) === JSON.stringify(b)
}

/** Called only after previewing the exact source against this document in the worker. */
export function applyFunction(source: string, languageVersion: CellFormula['language_version'] = 1,
  input?: CellFormula['input']): Command {
  return (state, dispatch) => {
    const target = functionTarget(state)
    const formula = { language_version: languageVersion, source, ...(input && { input }) }
    if (!target || !validFormula(formula) || (source === target.source && sameInput(input, target.input))) return false
    const tr = changeCell(target, formula)
    if (referenceInfo(tr.doc).count > 512) return false
    dispatch?.(tr.scrollIntoView())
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
