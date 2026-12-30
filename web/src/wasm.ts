import type { DocumentBody, EditableBody } from './reader/types.ts'
import type { Evaluation } from './functions/values.ts'
import type { AnyReferenceNode, RangeTarget } from './references/types.ts'
import init, { range_basis, ReferenceSession, analyze_overview, decode as decodeWasm, encode_write, evaluate_functions, preview_function, summary_units, validate_draft_body } from './generated/sousarc_ssdf.js'
import { DescriptionInputError, overviewProblem, summaryProblem } from './descriptions.ts'
import { createWasmLoader } from './wasmInput.ts'

export interface OverviewAnalysis {
  html: string
  text: string
  blocks: string[]
  units: number
}

const load = createWasmLoader(init, new URL('./generated/sousarc_ssdf_bg.wasm', import.meta.url))

export async function decode(kind: string, bytes: Uint8Array) {
  await load()
  return decodeWasm(kind, bytes)
}

export async function validateDraftBody(body: EditableBody): Promise<EditableBody> {
  await load()
  return validate_draft_body(body)
}

export async function createReferenceSession(documentKey: string, body: EditableBody, refs: AnyReferenceNode[]) {
  await load()
  return new ReferenceSession(documentKey, body, refs)
}

export async function createCalculationSession(documentKey: string, body: EditableBody, key?: string, source?: string) {
  await load()
  return ReferenceSession.calculation(documentKey, body, key, source)
}

export async function evaluateFunctions(body: DocumentBody<boolean>, key?: string, source?: string): Promise<Evaluation> {
  await load()
  if (key !== undefined && source !== undefined) return preview_function(body, key, source)
  return { results: evaluate_functions(body, key, source) }
}

export async function encodeWrite(kind: 'create' | 'update' | 'reorder' | 'movePage' | 'moveEntries' | 'library', value: unknown): Promise<Uint8Array> {
  await load()
  if (value && typeof value === 'object') {
    if ('short_summary' in value && typeof value.short_summary === 'string' && value.short_summary) {
      const error = summaryProblem(value.short_summary, summary_units(value.short_summary))
      if (error) throw new DescriptionInputError(error)
    }
    if ('overview_markdown' in value && typeof value.overview_markdown === 'string' && value.overview_markdown) {
      const overview: OverviewAnalysis = analyze_overview(value.overview_markdown)
      const error = overviewProblem(overview.units)
      if (error) throw new DescriptionInputError(error)
    }
  }
  return encode_write(kind, value)
}

export async function analyzeOverview(value: string): Promise<OverviewAnalysis> {
  await load()
  return analyze_overview(value)
}

export type DescriptionKind = 'summary' | 'overview'
export type DescriptionMeasurement = Pick<OverviewAnalysis, 'html' | 'units'>

export async function measureDescription(kind: DescriptionKind, source: string): Promise<DescriptionMeasurement> {
  await load()
  if (kind === 'summary') return { units: summary_units(source), html: '' }
  const { html, units }: OverviewAnalysis = analyze_overview(source)
  return { html, units }
}

export async function rangeBasis(documentKey: string, body: EditableBody, target: RangeTarget): Promise<string> {
  await load()
  return range_basis(documentKey, body, target)
}
