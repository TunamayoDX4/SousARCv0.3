import { GapCursor } from 'prosemirror-gapcursor'
import { closeHistory } from 'prosemirror-history'
import { NodeSelection, TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state'
import type { Evaluation } from '../functions/values.ts'
import type { FunctionOutput } from '../reader/types.ts'
import { docToBody, referenceInfo } from './adapter.ts'
import { dispatchBlockChange } from './blockDeletion.ts'
import { splitForBlock, replaceBlockWithInline } from './blockPosition.ts'
import { isRegion, readRegion, regionIssue, type BodyFunction } from './functionRegion.ts'
import { inlineBoundary } from './referenceRanges.ts'
import { newKey, schema } from './schema.ts'

const n = schema.nodes
export type BodyRequest = {
  state: EditorState
  type: BodyFunction['type']
  original?: BodyFunction
  outputKey?: string
}

export function editBodyFunction(state: EditorState, outputKey?: string): BodyRequest | null {
  const { selection } = state
  if (!(selection instanceof NodeSelection) || !isRegion(selection.node)) return null
  const original = readRegion(selection.node)
  if (outputKey && !original.outputs.some(output => output.key === outputKey)) return null
  return { state, type: original.type, original, outputKey }
}

export function canInsertFunction(state: EditorState, type: BodyFunction['type']) {
  const { selection } = state
  const { $from, $to } = selection
  if (selection instanceof GapCursor) {
    return type === 'block_function' && $from.parent.canReplaceWith($from.index(), $from.index(), n.block_function)
  }
  // Never fit a function into a cell, a heading, or a partial ruby base.
  return selection instanceof TextSelection && $from.parent.type === n.paragraph && $from.sameParent($to) &&
    inlineBoundary($from.parent, $from.parentOffset) && (selection.empty || inlineBoundary($to.parent, $to.parentOffset))
}

export function placeholderOutput(): FunctionOutput {
  return { key: newKey(), kind: 'number', formula: { language_version: 1, source: '0' } }
}

export function calculatedOutput(output: FunctionOutput, source: string, preview: Evaluation): FunctionOutput | undefined {
  const value = preview.results?.[output.key]
  const language_version = preview.languageVersion
  if (!source.trim() || preview.failed || preview.placementIssues?.[output.key] || !language_version ||
      !value || value.kind === 'error') return
  const { input } = output.formula
  if (input && language_version !== 4) return
  return { ...output, kind: value.kind, formula: { language_version, source, ...(input && { input }) } }
}

/** Apply to an isolated state first so split text identities and exported ranges are repaired for the trial. */
export function prepareBodyFunction(request: BodyRequest, region: BodyFunction) {
  const { state, original } = request
  if (regionIssue(region)) return
  if (original ? editBodyFunction(state)?.original?.key !== region.key : !canInsertFunction(state, region.type)) return
  const { from, to, $from } = state.selection
  const node = n[region.type].create(region)
  const tr = closeHistory(state.tr)
  let at = from
  if (original?.type === region.type) {
    // Attribute steps preserve exported endpoints, unlike replacing an entire leaf.
    tr.setNodeAttribute(from, 'name', region.name ?? null)
    tr.setNodeAttribute(from, 'outputs', region.outputs)
  } else if (node.isBlock && $from.parent.type === n.paragraph) {
    at = splitForBlock(tr, from, to, node)
  } else if (node.isInline && original?.type === 'block_function') {
    at = replaceBlockWithInline(tr, from, to, node)
  } else tr.replaceWith(from, to, node)
  const minimum = region.outputs.some(o => o.formula.language_version === 4) ? 15 : 14
  if (tr.doc.attrs.version < minimum) tr.setDocAttribute('version', minimum)
  if (referenceInfo(tr.doc).count > 512) return
  tr.setSelection(NodeSelection.create(tr.doc, at))
  return { tr, body: docToBody(state.apply(tr).doc) }
}

export function applyBodyFunction(state: EditorState, tr: Transaction): Command {
  return (current, dispatch, view) => {
    if (current.doc !== state.doc || !current.selection.eq(state.selection)) return false
    if (view) {
      dispatchBlockChange(view, tr)
      // The user may have declined the loss of an existing output.
      return view.state.doc !== current.doc
    }
    dispatch?.(tr)
    return true
  }
}
