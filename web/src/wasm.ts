import init, { analyze_overview, decode as decodeWasm, encode_write, summary_units } from './generated/sousarc_ssdf.js'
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

export async function encodeWrite(kind: 'create' | 'update' | 'reorder' | 'movePage' | 'library', value: unknown): Promise<Uint8Array> {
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

export async function summaryUnits(value: string): Promise<number> {
  await load()
  return summary_units(value)
}

export async function analyzeOverview(value: string): Promise<OverviewAnalysis> {
  await load()
  return analyze_overview(value)
}
