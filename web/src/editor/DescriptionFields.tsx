import { useId, useState } from 'react'
import {
  hasSummaryLineBreak, meterState, overviewLimit, overviewProblem, summaryLimit, summaryLineProblem, summaryProblem,
  type DescriptionInput,
} from '../descriptions.ts'
import type { OpenDocumentLink } from '../reader/documentLink.ts'
import { OverviewMarkup, useMeasurement } from '../reader/Overview.tsx'
import { measureOverview, measureSummary } from './measureDescriptions.ts'

const percent = new Intl.NumberFormat('ja-JP', { style: 'percent', maximumFractionDigits: 1 })
const emptyOverview = { html: '', units: 0 }

export function useDescriptionFields(value: DescriptionInput, scope?: string) {
  const summary = useMeasurement(value.short_summary, measureSummary, 0, scope)
  const overview = useMeasurement(value.overview_markdown, measureOverview, emptyOverview, scope)
  const shownSummary = summary.phase === 'ready' ? summary.value : summary.phase === 'loading' ? summary.previous : undefined
  const shownOverview = overview.phase === 'ready' ? overview.value : overview.phase === 'loading' ? overview.previous : undefined
  const summaryIssue = summary.phase === 'error' ? '一言要約の長さを計測できませんでした。'
    : summaryProblem(value.short_summary, summary.phase === 'ready' ? summary.value : 0)
  const overviewIssue = overview.phase === 'error' ? '概要を解析できませんでした。'
    : overview.phase === 'ready' ? overviewProblem(overview.value.units) : ''
  return {
    summaryUnits: shownSummary, summaryIssue, summaryValid: summary.phase === 'ready' && !summaryIssue,
    summaryPending: summary.phase === 'loading',
    overviewUnits: shownOverview?.units, overviewIssue, overviewValid: overview.phase === 'ready' && !overviewIssue,
    overviewPending: overview.phase === 'loading',
    preview: shownOverview?.html ?? '',
  }
}

function UnitMeter({ units, limit, label, id, pending }: {
  units: number | undefined; limit: number; label: string; id: string; pending: boolean
}) {
  const count = units ?? 0
  const remaining = limit - count
  const usage = `${count} / ${limit}（半角換算、${percent.format(count / limit)}）`
  const balance = remaining >= 0 ? `残り ${remaining}` : `${-remaining} 超過`
  return <div className="description-meter" id={id} aria-busy={pending}
    data-usage={units === undefined ? undefined : meterState(units, limit)}>
    <meter aria-label={`${label}の使用量`} aria-valuetext={`${usage}、${balance}`}
      aria-hidden={units === undefined} min={0} max={limit} value={Math.min(count, limit)} />
    <span>{units === undefined ? `— / ${limit}（半角換算）` : `${usage} ${balance}`}</span>
  </div>
}

export function DescriptionFields({ value, analysis, onSummary, onOverview, onDocumentLink, disabled }: {
  value: DescriptionInput
  analysis: ReturnType<typeof useDescriptionFields>
  onSummary: (value: string) => void
  onOverview: (value: string) => void
  onDocumentLink?: OpenDocumentLink
  disabled?: boolean
}) {
  const id = useId()
  const [multilinePaste, setMultilinePaste] = useState(false)
  const summaryIssue = analysis.summaryIssue || (multilinePaste ? summaryLineProblem : '')

  return <div className="description-fields">
    <div className="description-field">
      <label htmlFor={`${id}-summary`}>一言要約（任意）</label>
      <input id={`${id}-summary`} type="text" value={value.short_summary} disabled={disabled}
        aria-invalid={!!analysis.summaryIssue} aria-describedby={`${id}-summary-units${summaryIssue ? ` ${id}-summary-issue` : ''}`}
        onChange={event => { setMultilinePaste(false); onSummary(event.target.value) }}
        onPaste={event => {
          if (hasSummaryLineBreak(event.clipboardData.getData('text/plain'))) {
            event.preventDefault()
            setMultilinePaste(true)
          }
        }}
        onDrop={event => {
          if (hasSummaryLineBreak(event.dataTransfer.getData('text/plain'))) {
            event.preventDefault()
            setMultilinePaste(true)
          }
        }} />
      <UnitMeter id={`${id}-summary-units`} label="一言要約" units={analysis.summaryUnits} limit={summaryLimit}
        pending={analysis.summaryPending} />
      {summaryIssue && <p className="description-issue" id={`${id}-summary-issue`} role="alert">{summaryIssue}</p>}
    </div>
    <div className="description-field">
      <label htmlFor={`${id}-overview`}>概要（任意、Markdown）</label>
      <textarea id={`${id}-overview`} rows={4} value={value.overview_markdown} disabled={disabled}
        aria-invalid={!!analysis.overviewIssue}
        aria-describedby={`${id}-overview-units${analysis.overviewIssue ? ` ${id}-overview-issue` : ''}`}
        onChange={event => onOverview(event.target.value)} />
      <UnitMeter id={`${id}-overview-units`} label="概要" units={analysis.overviewUnits} limit={overviewLimit}
        pending={analysis.overviewPending} />
      {analysis.overviewIssue && <p className="description-issue" id={`${id}-overview-issue`} role="alert">{analysis.overviewIssue}</p>}
      {value.overview_markdown && <details className="description-preview">
        <summary>概要のプレビュー</summary>
        {analysis.preview && <OverviewMarkup html={analysis.preview} onDocumentLink={onDocumentLink} />}
      </details>}
    </div>
  </div>
}
