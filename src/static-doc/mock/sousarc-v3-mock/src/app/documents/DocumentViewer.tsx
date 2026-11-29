import DocumentContent from './DocumentContent.tsx'
import { useDocumentSource } from './useDocumentSource.ts'

function DocumentViewer({ path, title, revision }: { path: string; title: string; revision: number }) {
  const { source, retry } = useDocumentSource(path, revision)

  return (
    <article className="doc-viewer document-theme" aria-label={`${title}の本文`} aria-busy={source.status === 'loading'}>
      {source.status === 'ready' && <DocumentContent document={source.document} />}
      {source.status === 'loading' && <p className="doc-viewer-status" role="status">読み込み中…</p>}
      {source.status === 'error' && (
        <div className="doc-viewer-status">
          <p role="alert">本文を読み込めませんでした。{source.message}</p>
          <button type="button" className="ui-button" onClick={retry}>本文を再試行</button>
        </div>
      )}
    </article>
  )
}

export default DocumentViewer
