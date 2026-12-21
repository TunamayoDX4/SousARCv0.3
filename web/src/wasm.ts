import type { DocumentBody, EditableBody } from './reader/types.ts'
import type { FormulaResults } from './functions/values.ts'
import type { ReferenceNode } from './references/types.ts'
import init, { ReferenceSession, analyze_overview, decode as decodeWasm, encode_write, evaluate_functions, summary_units, validate_draft_body } from './generated/sousarc_ssdf.js'
import { overviewProblem, summaryProblem } from './descriptions.ts'

export interface OverviewAnalysis {
  html: string
  text: string
  blocks: string[]
  units: number
}

let loading: ReturnType<typeof init> | undefined
function load() {
  loading ??= init().catch((error) => {
    loading = undefined
    throw error
  })
  return loading
}

export async function decode(kind: string, bytes: Uint8Array) {
  await load()
  return decodeWasm(kind, bytes)
}

export async function validateDraftBody(body: EditableBody): Promise<EditableBody> {
  await load()
  return validate_draft_body(body)
}

export async function createReferenceSession(documentKey: string, body: EditableBody, refs: ReferenceNode[]) {
  await load()
  return new ReferenceSession(documentKey, body, refs)
}

export async function evaluateFunctions(body: DocumentBody<boolean>, key?: string, source?: string): Promise<FormulaResults> {
  await load()
  return evaluate_functions(body, key, source)
}

export async function encodeWrite(kind: 'create' | 'update' | 'reorder' | 'movePage' | 'moveEntries' | 'library', value: unknown): Promise<Uint8Array> {
  await load()
  if (value && typeof value === 'object') {
    if ('short_summary' in value && typeof value.short_summary === 'string' && value.short_summary) {
      const error = summaryProblem(value.short_summary, summary_units(value.short_summary))
      if (error) throw new Error(error)
    }
    if ('overview_markdown' in value && typeof value.overview_markdown === 'string' && value.overview_markdown) {
      const overview: OverviewAnalysis = analyze_overview(value.overview_markdown)
      const error = overviewProblem(overview.units)
      if (error) throw new Error(error)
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
