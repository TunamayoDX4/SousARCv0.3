export type FindingKind = 'missing' | 'contradiction' | 'clarification'

export interface ReviewSource {
  id: string
  kind: 'sousarc' | 'code' | 'official' | 'guide'
  title: string
  itemId?: string
  url?: string
  heading?: string
  location?: string
  status?: string
  checkedAt: string
}

export interface AiResearch {
  question: string
  method: string
  deliverable: string
  humanDecision: string
}

export interface Finding {
  id: string
  kind: FindingKind
  title: string
  summary: string
  impact: string
  sourceIds: string[]
  toDocument: string[]
  aiResearch: AiResearch[]
  decisionNeeded: string
}

export interface FeatureReview {
  schemaVersion: 1
  feature: { id: string; title: string; summary: string }
  checkedAt: string
  sources: ReviewSource[]
  findings: Finding[]
}

function invalid(path: string, expected: string): never {
  throw new Error(`資料データの${path}: ${expected}`)
}

function object(value: unknown, path: string): Record<string, unknown> {
  if (!value || typeof value !== 'object' || Array.isArray(value)) invalid(path, 'オブジェクトが必要です。')
  return value as Record<string, unknown>
}

function text(value: unknown, path: string): asserts value is string {
  if (typeof value !== 'string' || !value.trim()) invalid(path, '空でない文字列が必要です。')
}

function list(value: unknown, path: string): asserts value is unknown[] {
  if (!Array.isArray(value) || value.length === 0) invalid(path, '空でない配列が必要です。')
}

function date(value: unknown, path: string) {
  text(value, path)
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})$/.test(value)
    || !Number.isFinite(Date.parse(value))) invalid(path, 'タイムゾーン付きのISO 8601日時が必要です。')
}

function identifier(value: unknown, path: string, ids: Set<string>, prefix?: string) {
  text(value, path)
  if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(value)) invalid(path, '固定アンカーに使える英小文字・数字・ハイフンのIDが必要です。')
  if (prefix && !value.startsWith(`${prefix}-`)) invalid(path, `IDは${prefix}-で始めてください。`)
  if (ids.has(value)) invalid(path, `ID「${value}」が重複しています。`)
  ids.add(value)
}

// Validate canonical JSON once for both the screen and its data tests.
export function parseReviewCorpus(input: unknown): FeatureReview[] {
  list(input, '機能一覧')
  const ids = new Set<string>()
  for (const [index, value] of input.entries()) {
    const path = `機能一覧[${index}]`
    const review = object(value, path)
    if (review.schemaVersion !== 1) invalid(`${path}.schemaVersion`, '対応するバージョンは1です。')
    const feature = object(review.feature, `${path}.feature`)
    identifier(feature.id, `${path}.feature.id`, ids)
    const prefix = feature.id as string
    text(feature.title, `${path}.feature.title`)
    text(feature.summary, `${path}.feature.summary`)
    date(review.checkedAt, `${path}.checkedAt`)
    list(review.sources, `${path}.sources`)
    const sourceIds = new Set<string>()
    for (const [sourceIndex, value] of review.sources.entries()) {
      const sourcePath = `${path}.sources[${sourceIndex}]`
      const source = object(value, sourcePath)
      identifier(source.id, `${sourcePath}.id`, ids, prefix)
      sourceIds.add(source.id as string)
      text(source.title, `${sourcePath}.title`)
      date(source.checkedAt, `${sourcePath}.checkedAt`)
      for (const key of ['itemId', 'url', 'heading', 'location', 'status']) {
        if (source[key] !== undefined) text(source[key], `${sourcePath}.${key}`)
      }
      switch (source.kind) {
        case 'sousarc':
          text(source.itemId, `${sourcePath}.itemId`)
          text(source.heading, `${sourcePath}.heading`)
          break
        case 'code': text(source.location, `${sourcePath}.location`); break
        case 'official': text(source.url, `${sourcePath}.url`); break
        case 'guide': text(source.heading, `${sourcePath}.heading`); break
        default: invalid(`${sourcePath}.kind`, 'sousarc・code・official・guideのいずれかが必要です。')
      }
      if (source.url !== undefined && !/^https?:\/\//.test(source.url as string)) {
        invalid(`${sourcePath}.url`, 'httpまたはhttpsのURLが必要です。')
      }
    }
    list(review.findings, `${path}.findings`)
    for (const [findingIndex, value] of review.findings.entries()) {
      const findingPath = `${path}.findings[${findingIndex}]`
      const finding = object(value, findingPath)
      identifier(finding.id, `${findingPath}.id`, ids, prefix)
      if (!['missing', 'contradiction', 'clarification'].includes(finding.kind as string)) {
        invalid(`${findingPath}.kind`, 'missing・contradiction・clarificationのいずれかが必要です。')
      }
      for (const key of ['title', 'summary', 'impact', 'decisionNeeded']) text(finding[key], `${findingPath}.${key}`)
      for (const key of ['sourceIds', 'toDocument']) {
        list(finding[key], `${findingPath}.${key}`)
        for (const value of finding[key]) {
          text(value, `${findingPath}.${key}`)
          if (key === 'sourceIds' && !sourceIds.has(value)) invalid(`${findingPath}.sourceIds`, `同じファイルに出典「${value}」がありません。`)
        }
      }
      list(finding.aiResearch, `${findingPath}.aiResearch`)
      for (const [researchIndex, value] of finding.aiResearch.entries()) {
        const researchPath = `${findingPath}.aiResearch[${researchIndex}]`
        const research = object(value, researchPath)
        for (const key of ['question', 'method', 'deliverable', 'humanDecision']) text(research[key], `${researchPath}.${key}`)
      }
    }
  }
  return input as FeatureReview[]
}
