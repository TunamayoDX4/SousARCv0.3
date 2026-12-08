import { useRef } from 'react'
import { emptyDescriptions, type DescriptionInput } from '../descriptions.ts'
import { DescriptionFields, useDescriptionFields } from '../editor/DescriptionFields.tsx'
import { ResourceStatus } from './ResourceStatus.tsx'
import { useDocumentLinkNavigation, type OpenLinkedEntry } from './useDocumentLinkNavigation.ts'

export type DocumentMetadata = DescriptionInput & { title: string; id: string }
export const emptyMetadata: DocumentMetadata = { title: '', id: '', ...emptyDescriptions }

export function DocumentCreationForm({ value, change, create, cancel, disabled, closeDisabled, submitDisabled,
  workshop, destination, onOpenLink }: {
  value: DocumentMetadata
  change: (value: DocumentMetadata) => void
  create: (value: DocumentMetadata) => void
  cancel: () => void
  disabled: boolean
  closeDisabled: boolean
  submitDisabled?: boolean
  workshop?: boolean
  destination?: string
  onOpenLink?: OpenLinkedEntry
}) {
  const analysis = useDescriptionFields(value)
  const link = useDocumentLinkNavigation(onOpenLink)
  const composing = useRef(false)
  const compositionEnter = useRef(false)
  const canCreate = !disabled && !submitDisabled && !!value.title.trim() && (!workshop || !!value.id.trim())
    && (workshop || (analysis.summaryValid && analysis.overviewValid))

  return <form onCompositionStartCapture={() => { composing.current = true }}
    onCompositionEndCapture={() => { composing.current = false }}
    onKeyDownCapture={event => {
      if (event.key !== 'Enter' || (!event.nativeEvent.isComposing && event.nativeEvent.keyCode !== 229 && !composing.current)) return
      compositionEnter.current = true
      window.setTimeout(() => { compositionEnter.current = false }, 0)
    }}
    onSubmit={event => {
      event.preventDefault()
      if (!canCreate || composing.current || compositionEnter.current) return
      create({ ...value, title: value.title.trim(), id: value.id.trim() })
    }}>
    {destination && <p>作成先　{destination}</p>}
    <label>タイトル<input autoFocus required value={value.title} disabled={disabled}
      onChange={event => change({ ...value, title: event.target.value })} /></label>
    <label>ID{!workshop && '（任意）'}<input required={workshop} value={value.id} disabled={disabled}
      onChange={event => change({ ...value, id: event.target.value })} /></label>
    {!workshop && <>
      <DescriptionFields value={value} analysis={analysis} disabled={disabled} onDocumentLink={link.follow}
        onSummary={short_summary => change({ ...value, short_summary })}
        onOverview={overview_markdown => change({ ...value, overview_markdown })} />
      <ResourceStatus name="リンク先の文書" phase={link.phase} retry={link.retry} />
    </>}
    <div className="reader-document-creation-actions">
      <button type="submit" disabled={!canCreate}>作成</button>
      <button type="button" disabled={closeDisabled} onClick={cancel}>キャンセル</button>
    </div>
  </form>
}
