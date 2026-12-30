export class DescriptionInputError extends Error {}

export interface DescriptionInput {
  short_summary: string
  overview_markdown: string
}

export const emptyDescriptions: DescriptionInput = { short_summary: '', overview_markdown: '' }
export const summaryLimit = 80
export const overviewLimit = 600
export const summaryLineProblem = '一言要約は1行で入力してください。'

export function creationDescriptions(value: DescriptionInput): Partial<DescriptionInput> {
  const fields: Partial<DescriptionInput> = {}
  if (value.short_summary) fields.short_summary = value.short_summary
  if (value.overview_markdown) fields.overview_markdown = value.overview_markdown
  return fields
}

export function hasSummaryLineBreak(value: string) {
  return /[\n\r\u000b\u000c\u0085\u2028\u2029]/.test(value)
}

export function summaryProblem(value: string, units: number) {
  if (hasSummaryLineBreak(value)) return summaryLineProblem
  if (units > summaryLimit) return '一言要約は半角換算80以内で入力してください。'
  return ''
}

export function overviewProblem(units: number) {
  return units > overviewLimit ? '概要は表示文字で半角換算600以内で入力してください。' : ''
}

export function meterState(units: number, limit: number) {
  if (units > limit) return 'over'
  if (units >= limit * 0.8) return 'near'
  return 'normal'
}
