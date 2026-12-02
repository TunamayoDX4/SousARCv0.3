import { useId, useState } from 'react'
import {
  hasSummaryLineBreak, meterState, overviewLimit, overviewProblem, summaryLimit, summaryLineProblem, summaryProblem,
  type DescriptionInput,
} from '../descriptions.ts'
import type { OpenDocumentLink } from '../reader/documentLink.ts'
import { OverviewMarkup, useMeasurement, useOverview } from '../reader/Overview.tsx'

async function measureSummary(value: string) {
  return (await import('../wasm.ts')).summaryUnits(value)
}

const percent = new Intl.NumberFormat('ja-JP', { style: 'percent', maximumFractionDigits: 1 })

export function useDescriptionFields(value: DescriptionInput) {
  const summary = useMeasurement(value.short_summary, measureSummary, 0)
  const overview = useOverview(value.overview_markdown)
  const summaryUnits = summary.phase === 'ready' ? summary.value : undefined
  const overviewUnits = overview.phase === 'ready' ? overview.value.units : undefined
  const summaryIssue = summary.phase === 'error' ? '一言要約の長さを計測できませんでした。'
    : summaryProblem(value.short_summary, summaryUnits ?? 0)
  const overviewIssue = overview.phase === 'error' ? '概要を解析できませんでした。' : overviewProblem(overviewUnits ?? 0)
  return {
    summaryUnits, summaryIssue, summaryValid: summaryUnits !== undefined && !summaryIssue,
    overviewUnits, overviewIssue, overviewValid: overviewUnits !== undefined && !overviewIssue,
    preview: overview.phase === 'ready' ? overview.value.html : '',
  }
}

function UnitMeter({ units, limit, label, id }: { units: number | undefined; limit: number; label: string; id: string }) {
  if (units === undefined) return <div className="description-meter" id={id}>— / {limit}（半角換算）</div>
  const remaining = limit - units
  const usage = `${units} / ${limit}（半角換算、${percent.format(units / limit)}）`
  const balance = remaining >= 0 ? `残り ${remaining}` : `${-remaining} 超過`
  return <div className="description-meter" id={id} data-usage={meterState(units, limit)}>
    <meter aria-label={`${label}の使用量`} aria-valuetext={`${usage}、${balance}`}
      min={0} max={limit} value={Math.min(units, limit)} />
    <span>{usage} {balance}</span>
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
      <UnitMeter id={`${id}-summary-units`} label="一言要約" units={analysis.summaryUnits} limit={summaryLimit} />
      {summaryIssue && <p className="description-issue" id={`${id}-summary-issue`} role="alert">{summaryIssue}</p>}
    </div>
    <div className="description-field">
      <label htmlFor={`${id}-overview`}>概要（任意、Markdown）</label>
      <textarea id={`${id}-overview`} rows={4} value={value.overview_markdown} disabled={disabled}
        aria-invalid={!!analysis.overviewIssue}
        aria-describedby={`${id}-overview-units${analysis.overviewIssue ? ` ${id}-overview-issue` : ''}`}
        onChange={event => onOverview(event.target.value)} />
      <UnitMeter id={`${id}-overview-units`} label="概要" units={analysis.overviewUnits} limit={overviewLimit} />
      {analysis.overviewIssue && <p className="description-issue" id={`${id}-overview-issue`} role="alert">{analysis.overviewIssue}</p>}
      {value.overview_markdown && <details className="description-preview">
        <summary>概要のプレビュー</summary>
        {analysis.preview && <OverviewMarkup html={analysis.preview} onDocumentLink={onDocumentLink} />}
      </details>}
    </div>
  </div>
}
