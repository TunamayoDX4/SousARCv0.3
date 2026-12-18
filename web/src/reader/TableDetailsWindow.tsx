import { useId, useRef, useState } from 'react'
import { measureSummary } from '../editor/measureDescriptions.ts'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import { useMeasurement } from './Overview.tsx'
import { tableDescriptionLimit, tableDetailsIssue, tableHeaderLabels, tableNameLimit, type TableDetails } from './tableDetails.ts'
import type { HeaderPosition } from './types.ts'
import './table-details.css'

export function TableDetailsWindow({ details, close }: { details: TableDetails; close: () => void }) {
  return <WindowWidget mode="modal" title="表の詳細" className="table-details-window" onClose={close}>
    <dl className="table-details">
      <dt>ID</dt><dd>{details.id || '—'}</dd>
      <dt>表示名</dt><dd>{details.displayName || '—'}</dd>
      <dt>説明</dt><dd>{details.description || '—'}</dd>
      <dt>見出し位置</dt><dd>{tableHeaderLabels[details.headerPosition]}</dd>
    </dl>
  </WindowWidget>
}

export function TableSettingsWindow({ initial, otherIds, apply, close }: {
  initial: TableDetails; otherIds: ReadonlySet<string>; apply: (details: TableDetails) => void; close: () => void
}) {
  const [details, setDetails] = useState(initial)
  const composing = useRef(false)
  const issueId = useId()
  const name = useMeasurement(details.displayName, measureSummary, 0)
  const description = useMeasurement(details.description, measureSummary, 0)
  const error = name.phase === 'error' || description.phase === 'error'
  const issue = error ? 'テキストの長さを計測できませんでした。' :
    tableDetailsIssue(details, name.phase === 'ready' ? name.value : 0,
      description.phase === 'ready' ? description.value : 0, otherIds)
  const ready = name.phase === 'ready' && description.phase === 'ready' && !issue

  return <WindowWidget mode="modal" title="表の詳細設定" className="table-details-window" onClose={close}>
    <form className="table-settings-form" aria-describedby={issue ? issueId : undefined}
      onCompositionStart={() => { composing.current = true }} onCompositionEnd={() => { composing.current = false }}
      onKeyDown={event => {
        if ((event.key === 'Enter' || event.key === 'Escape') &&
            (composing.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229)) event.preventDefault()
      }}
      onSubmit={event => {
        event.preventDefault()
        if (ready && !composing.current) apply(details)
      }}>
      <label>ID<input autoFocus value={details.id} onChange={event => setDetails({ ...details, id: event.target.value })} /></label>
      <label>表示名
        <input value={details.displayName} onChange={event => setDetails({ ...details, displayName: event.target.value })} />
        <small>{name.phase === 'ready' ? name.value : '—'} / {tableNameLimit}（半角換算）</small>
      </label>
      <label>説明
        <textarea rows={4} value={details.description} onChange={event => setDetails({ ...details, description: event.target.value })} />
        <small>{description.phase === 'ready' ? description.value : '—'} / {tableDescriptionLimit}（半角換算）</small>
      </label>
      <label>見出し位置
        <select value={details.headerPosition} onChange={event => setDetails({ ...details, headerPosition: event.target.value as HeaderPosition })}>
          {Object.entries(tableHeaderLabels).map(([position, label]) => <option key={position} value={position}>{label}</option>)}
        </select>
      </label>
      {issue && <p id={issueId} role="status">{issue}</p>}
      {error && <button type="button" onClick={() => { name.retry(); description.retry() }}>長さを再計測</button>}
      <div className="table-settings-actions">
        <button type="button" onClick={close}>キャンセル</button>
        <button type="submit" disabled={!ready}>適用</button>
      </div>
    </form>
  </WindowWidget>
}
