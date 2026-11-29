import type { FeatureReview, Finding, FindingKind, ReviewSource } from './schema.ts'

export const kindLabels: Record<FindingKind, string> = {
  missing: '不足',
  contradiction: '矛盾',
  clarification: '要明確化',
}

export interface ReviewEntry {
  review: FeatureReview
  finding: Finding
  sources: ReviewSource[]
}

export interface ReviewFilter {
  featureId: string
  kind: string
  query: string
}

export function researchId(findingId: string, index: number) {
  return `${findingId}-research-${index + 1}`
}

export function entriesOf(reviews: FeatureReview[]): ReviewEntry[] {
  return reviews.flatMap((review) => review.findings.map((finding) => ({
    review,
    finding,
    sources: finding.sourceIds.map((id) => review.sources.find((source) => source.id === id)!),
  })))
}

function searchText({ review, finding, sources }: ReviewEntry) {
  return [
    ...Object.values(review.feature), review.checkedAt,
    finding.id, kindLabels[finding.kind], finding.title, finding.summary, finding.impact,
    ...finding.sourceIds, ...finding.toDocument, finding.decisionNeeded,
    ...finding.aiResearch.flatMap((research) => Object.values(research)),
    ...sources.flatMap((source) => Object.values(source)),
  ].join('\n').toLocaleLowerCase('ja-JP')
}

export function filterEntries(entries: ReviewEntry[], filter: ReviewFilter): ReviewEntry[] {
  const query = filter.query.trim().toLocaleLowerCase('ja-JP')
  return entries.filter((entry) => (!filter.featureId || entry.review.feature.id === filter.featureId)
    && (!filter.kind || entry.finding.kind === filter.kind)
    && (!query || searchText(entry).includes(query)))
}

export function countKinds(entries: ReviewEntry[]) {
  return entries.reduce((counts, { finding }) => {
    counts[finding.kind]++
    return counts
  }, { missing: 0, contradiction: 0, clarification: 0 })
}

export function formatDate(value: string) {
  return new Intl.DateTimeFormat('ja-JP', {
    timeZone: 'Asia/Tokyo', year: 'numeric', month: '2-digit', day: '2-digit',
    hour: '2-digit', minute: '2-digit', hour12: false,
  }).format(new Date(value)) + ' JST'
}
