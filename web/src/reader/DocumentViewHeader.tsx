import { Fragment, useRef, useState, type ReactNode } from 'react'
import { collectionLayouts, collectionSorts, isCollectionLayout, isCollectionSort, type CollectionDisplay } from './collectionSettings.ts'
import { copyDocumentLink } from './linkService.ts'
import type { DocumentHeader, Entry } from './types.ts'
import { headerActions } from './useEditorActions'

const tagKinds = { global: 'Global Tag', workshop: 'WorkShop Local Tag', book: 'Book Local Tag' }

function kindLabel(entry: Entry) {
  switch (entry.kind) {
    case 'book': return 'Book'
    case 'page': return 'Page'
    case 'tag': return entry.scope ? tagKinds[entry.scope] : 'Tag'
  }
}

function Address({ breadcrumbs, onOpen }: {
  breadcrumbs: DocumentHeader['breadcrumbs']
  onOpen: (entry: Entry) => void
}) {
  const [copy, setCopy] = useState<Awaited<ReturnType<typeof copyDocumentLink>> | null>(null)
  const copying = useRef<ReturnType<typeof copyDocumentLink> | null>(null)
  async function copyAddress() {
    setCopy(null)
    const attempt = copyDocumentLink(breadcrumbs)
    copying.current = attempt
    const result = await attempt
    if (copying.current === attempt) setCopy(result)
  }

  return <>
    <div className="reader-document-address">
      <nav aria-label="文書の階層 ID">
        {breadcrumbs.map(({ segment, entry }, index) => (
          <Fragment key={index}>
            {index > 0 && <span aria-hidden="true">/</span>}
            {entry ? <button type="button" title={entry.title} onClick={() => onOpen(entry)}>
              {segment}
            </button> : <span aria-current={index === breadcrumbs.length - 1 ? 'page' : undefined}>{segment}</span>}
          </Fragment>
        ))}
      </nav>
      <button type="button" onClick={() => void copyAddress()}>アドレスをコピー</button>
      {copy?.copied && <span role="status">コピーしました</span>}
    </div>
    {copy && !copy.copied && <input className="reader-document-copy" aria-label="コピー用の文書 URL" type="text"
      readOnly value={copy.url} autoFocus onFocus={event => event.currentTarget.select()} />}
  </>
}

export function DocumentViewHeader({ entry, info, failed, retry, onOpen, onCreateChild, onUpdate, collectionSwitch, onHealth }: {
  entry: Entry
  info: DocumentHeader | null
  failed: boolean
  retry: () => void
  onOpen: (entry: Entry) => void
  onCreateChild: (entry: Entry, trigger: HTMLButtonElement) => void
  onUpdate: (entry: Entry) => void
  collectionSwitch: ReactNode
  onHealth?: () => void
}) {
  const isDocument = entry.kind !== 'tag'
  const actions = headerActions(info, onCreateChild, onUpdate)

  return (
    <header className="reader-document-header" role="group" aria-label="文書情報">
      {info && <Address breadcrumbs={info.breadcrumbs} onOpen={onOpen} />}
      <div className="reader-document-title">
        <strong>{info?.entry.title ?? entry.title}</strong>
        <span className="reader-document-kind">{kindLabel(entry)}</span>
        <div className="reader-document-actions">
          {collectionSwitch}
          {entry.kind === 'book' && onHealth && <button type="button" disabled={!info} aria-haspopup="dialog" onClick={onHealth}>参照の健全性</button>}
          <button type="button" data-reader-menu aria-label="文書のメニュー" aria-haspopup="menu" title="文書のメニュー">⋯</button>
          {isDocument && <button type="button" data-create-child disabled={!actions.createChild}
            onClick={event => actions.createChild?.(event.currentTarget)}>子ページ作成</button>}
          {(isDocument || entry.scope !== 'global')
            && <button type="button" disabled={!actions.update} onClick={actions.update}>編集</button>}
        </div>
      </div>
      {info?.short_summary && <p className="reader-document-summary"><span>一言要約</span> {info.short_summary}</p>}
      {!!info?.tags.length && <ul className="reader-document-tags" aria-label="付与タグ">
        {info.tags.map(tag => <li key={tag.key}>
          <button type="button" title={tag.id ?? undefined} onClick={() => onOpen(tag)}>
            {tag.title} <small>{kindLabel(tag)}</small>
          </button>
        </li>)}
      </ul>}
      {failed && <div className="reader-document-header-error">
        <span role="alert">文書情報を読み込めませんでした。</span>
        <button type="button" onClick={retry}>再試行</button>
      </div>}
    </header>
  )
}

export function CollectionViewHeader({ title, summary, count, display, onChange, onReturn }: {
  title: string
  summary: string | null | undefined
  count?: number
  display: CollectionDisplay
  onChange: (display: CollectionDisplay) => void
  onReturn: () => void
}) {
  return <header className="reader-document-header reader-collection-header">
    <div className="reader-document-title">
      <h1>{title}</h1>
      <button type="button" data-collection-switch="return" onClick={onReturn}>本文に戻る</button>
    </div>
    {summary && <p className="reader-document-summary">{summary}</p>}
    <div className="reader-collection-controls" data-reader-collection>
      <label>表示形式
        <select value={display.layout} onChange={event => {
          const layout = event.target.value
          if (isCollectionLayout(layout)) onChange({ ...display, layout })
        }}>
          {Object.entries(collectionLayouts).map(([value, label]) => <option value={value} key={value}>{label}</option>)}
        </select>
      </label>
      <label>並び順
        <select value={display.sort} onChange={event => {
          const sort = event.target.value
          if (isCollectionSort(sort)) onChange({ ...display, sort })
        }}>
          {Object.entries(collectionSorts).map(([value, label]) => <option value={value} key={value}>{label}</option>)}
        </select>
      </label>
      <span aria-live="polite">{count === undefined ? '' : `${count}件`}</span>
    </div>
  </header>
}
