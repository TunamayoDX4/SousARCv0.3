import type { CellFormula, FunctionOutput } from '../reader/types.ts'
import { prepareBodyFunction, type BodyRequest } from './bodyFunctions.ts'
import { trialFormula } from './functionCells.ts'
import { inlineTarget } from './referencePickerModel.ts'
import { regionIssue, type BodyFunction } from './functionRegion.ts'

export type BodyDraft = {
  region: BodyFunction
  key: string
  source: string
  pending: ReadonlyMap<string, string>
}

// The editable source stays in draft.source. Only the trial definition
// changes when a selection is attached, replaced or removed.
export function withTrialInput(output: FunctionOutput, input: CellFormula['input']): FunctionOutput {
  // A retrieval's target constrains the trial before any source is read.
  if (input?.kind === 'retrieve' && !inlineTarget(input.target)) {
    return { ...output, kind: 'blocks', formula: { language_version: 4, source: 'selected().blocks()', input } }
  }
  return { ...output, kind: input ? 'inline' : 'number', formula: trialFormula(input) }
}

// Keep unfinished input outside the valid definitions used by the evaluator.
// A blank draft is significant: its trial definition contains a temporary 0.
export function switchOutput(draft: BodyDraft, region: BodyFunction, key: string): BodyDraft {
  const pending = new Map(draft.pending)
  const previous = region.outputs.find(item => item.key === draft.key)
  if (previous && previous.formula.source !== draft.source) pending.set(draft.key, draft.source)
  const selected = draft.region.outputs.find(item => item.key === key)
  const source = pending.get(key) ?? selected?.formula.source ?? ''
  pending.delete(key)
  return { region, key, source, pending }
}

export function prepareDraft(request: BodyRequest, region: BodyFunction, key: string, pending: BodyDraft['pending']) {
  const unfinished = region.outputs.find(item => pending.has(item.key))
  const first = region.outputs[0]
  // Never evaluate against the old formula of an unfinished output. When
  // moving a list inline, its old definition isn't legal even for a trial.
  const trialRegion: BodyFunction = unfinished ? {
    ...region, outputs: region.outputs.filter(item => !pending.has(item.key)),
  } : region.type === 'inline_function' && first.kind === 'blocks' ? {
    ...region, outputs: [withTrialInput(first, first.formula.input)],
  } : region
  let issue = regionIssue(unfinished ? region : trialRegion)
  const trial = prepareBodyFunction(request, trialRegion)
  if (!trial && !issue) issue = '参照は外部入力を含めて1文書512個までです。'
  // Adding an unnamed output invalidates the region until its name is
  // entered. Input assistance must still use the staged sibling definitions.
  const picker = trial?.body ?? (issue && trialRegion.outputs.length > 1
    ? prepareBodyFunction(request, { ...trialRegion, outputs: trialRegion.outputs.filter(item => item.key !== key) })?.body
    : undefined)
  return { unfinished, issue, trial, picker }
}
