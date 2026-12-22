import type { VisibleHit } from './PaneSearch'
import type { ReferenceNavigation } from './documentLink.ts'
import { fieldNames, kindNames, methodNames } from './searchSettings.ts'
import type { Entry, Workshop } from './types.ts'

const decimal = new Intl.NumberFormat('ja', { maximumSignificantDigits: 4 })
const method = (key: string) => methodNames[key as keyof typeof methodNames] ?? key

export function SearchHits({ hits, incomplete, workshops, across, onOpen }: {
  hits: VisibleHit[]; incomplete: boolean; workshops: Workshop[]; across: boolean
  onOpen: (entry: Entry, anchor: string | null, bodySearch: boolean, navigation?: ReferenceNavigation) => void
}) {
  const names = new Map(workshops.map(workshop => [workshop.key, workshop.title]))
  return <>
    <p role="status">{hits.length || incomplete ? hits.length + '件の検索結果' : '一致する文書はありません。'}
      {incomplete && '　検索の上限に達したため、一部の結果のみ表示しています。'}</p>
    <ul className="reader-links">{hits.map(({ entry, field, anchor, reference_key, snippet, score, evidence, proximity }, index) =>
      <li key={entry.key + ':' + index}>
        <button type="button" className="reader-link" onClick={() => onOpen(entry, reference_key ?? anchor, field === 'body',
          reference_key ? { target: 'insertion' } : undefined)}>
          <strong>{entry.title}</strong>
          <small>{[kindNames[entry.kind], entry.id, across && entry.workshop && names.get(entry.workshop), reference_key ? '参照本文' : fieldNames[field],
            anchor && (field === 'table' ? anchor : '§ ' + anchor), score !== undefined && 'スコア ' + decimal.format(score)].filter(Boolean).join(' · ')}</small>
          {snippet && snippet !== entry.title && <span>{snippet}</span>}
        </button>
        {proximity && <small className="search-distance">起点からの距離 {proximity.anchor_distance ?? '—'}
          {proximity.anchor_strength !== undefined && '（強さ ' + decimal.format(proximity.anchor_strength) + '）'}
          {' · 表示文書からの距離 ' + (proximity.active_distance ?? '—')}
          {proximity.active_strength !== undefined && '（強さ ' + decimal.format(proximity.active_strength) + '）'}
          {' · 距離による加点 ' + decimal.format(proximity.bonus)}</small>}
        {!!evidence?.length && <details className="search-evidence">
          <summary>一致の根拠（{evidence.length}）</summary>
          <ul>{evidence.map((e, i) => <li key={i}>
            {method(e.method)}「{e.term}」 · {fieldNames[e.field as keyof typeof fieldNames] ?? e.field}
            {e.anchor && (e.field === 'table' ? ' ' : ' § ') + e.anchor} · 断片 {e.fragment + 1} の {e.start}–{e.end} バイト
            {' · 寄与 ' + decimal.format(e.contribution)}
          </li>)}</ul>
        </details>}
      </li>)}</ul>
  </>
}
