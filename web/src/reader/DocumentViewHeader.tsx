import { Fragment, useState } from 'react'
import { documentUrl } from './documentAddress.ts'
import type { OpenDocumentLink } from './documentLink.ts'
import { DocumentOverview } from './Overview.tsx'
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
  const [copy, setCopy] = useState<'ready' | 'copied' | 'manual'>('ready')
  const path = breadcrumbs.map(crumb => crumb.segment).join('/')
  const url = documentUrl(path, location.origin)
  async function copyAddress() {
    try {
      await navigator.clipboard.writeText(url)
      setCopy('copied')
    } catch {
      setCopy('manual')
    }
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
      {copy === 'copied' && <span role="status">コピーしました</span>}
    </div>
    {copy === 'manual' && <input className="reader-document-copy" aria-label="コピー用の文書 URL" type="text"
      readOnly value={url} autoFocus onFocus={event => event.currentTarget.select()} />}
  </>
}

export function DocumentViewHeader({ entry, info, failed, retry, onOpen, onCreateChild, onUpdate, onDocumentLink }: {
  entry: Entry
  info: DocumentHeader | null
  failed: boolean
  retry: () => void
  onOpen: (entry: Entry) => void
  onCreateChild: (entry: Entry) => void
  onUpdate: (entry: Entry) => void
  onDocumentLink?: OpenDocumentLink
}) {
  const isDocument = entry.kind !== 'tag'
  const actions = headerActions(info, onCreateChild, onUpdate)
  const overview = info?.overview_markdown ?? ''
  const overviewText = info?.summary ?? ''

  return (
    <header className="reader-document-header" role="group" aria-label="文書情報">
      {info && <Address breadcrumbs={info.breadcrumbs} onOpen={onOpen} />}
      <div className="reader-document-title">
        <strong>{info?.entry.title ?? entry.title}</strong>
        <span className="reader-document-kind">{kindLabel(entry)}</span>
        {(isDocument || entry.scope !== 'global') && <div className="reader-document-actions">
          {isDocument && <button type="button" disabled={!actions.createChild} onClick={actions.createChild}>子ページ作成</button>}
          <button type="button" disabled={!actions.update} onClick={actions.update}>編集</button>
        </div>}
      </div>
      {info?.short_summary && <p className="reader-document-summary"><span>一言要約</span> {info.short_summary}</p>}
      {!!info?.tags.length && <ul className="reader-document-tags" aria-label="付与タグ">
        {info.tags.map(tag => <li key={tag.key}>
          <button type="button" title={tag.id ?? undefined} onClick={() => onOpen(tag)}>
            {tag.title} <small>{kindLabel(tag)}</small>
          </button>
        </li>)}
      </ul>}
      {(overview || overviewText) && <section className="reader-document-overview" aria-label="概要">
        <span className="reader-document-overview-label" aria-hidden="true">概要</span>
        <DocumentOverview markdown={overview} fallback={overviewText} onDocumentLink={onDocumentLink} />
      </section>}
      {failed && <div className="reader-document-header-error">
        <span role="alert">文書情報を読み込めませんでした。</span>
        <button type="button" onClick={retry}>再試行</button>
      </div>}
    </header>
  )
}
