import init, * as ssdf from './generated/sousarc_ssdf.js'
import { overviewProblem, summaryProblem } from './descriptions.ts'

export interface OverviewAnalysis {
  html: string
  text: string
  blocks: string[]
  units: number
}

interface DescriptionExports {
  summary_units(value: string): number
  analyze_overview(value: string): OverviewAnalysis
}

const descriptions: Partial<DescriptionExports> = ssdf as typeof ssdf & Partial<DescriptionExports>

function descriptionExport<K extends keyof DescriptionExports>(name: K): DescriptionExports[K] {
  const analyze = descriptions[name]
  if (!analyze) throw new Error('SSDF description export is unavailable: ' + name)
  return analyze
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
  return ssdf.decode(kind, bytes)
}

export async function encodeWrite(kind: 'create' | 'update' | 'reorder' | 'movePage' | 'library', value: unknown): Promise<Uint8Array> {
  await load()
  if (value && typeof value === 'object') {
    if ('short_summary' in value && typeof value.short_summary === 'string' && value.short_summary) {
      const error = summaryProblem(value.short_summary, descriptionExport('summary_units')(value.short_summary))
      if (error) throw new Error(error)
    }
    if ('overview_markdown' in value && typeof value.overview_markdown === 'string' && value.overview_markdown) {
      const error = overviewProblem(descriptionExport('analyze_overview')(value.overview_markdown).units)
      if (error) throw new Error(error)
    }
  }
  return ssdf.encode_write(kind, value)
}

export async function summaryUnits(value: string): Promise<number> {
  await load()
  return descriptionExport('summary_units')(value)
}

export async function analyzeOverview(value: string): Promise<OverviewAnalysis> {
  await load()
  return descriptionExport('analyze_overview')(value)
}
