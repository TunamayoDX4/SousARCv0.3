import { useFormulaResults } from '../functions/useFormulaResults.ts'
import { ReferenceProvider, ReferenceView } from '../references/ReferenceView.tsx'
import { DocumentBlocks } from './DocumentBlocks.tsx'
import type { OpenDocumentLink } from './documentLink.ts'
import type { DocumentBody } from './types.ts'

export { FormulaContent, renderInline } from './DocumentBlocks.tsx'

export function DocumentContent({ body, tabId, documentKey, refresh, onDocumentLink, archivePreview = false }: {
  body: DocumentBody<boolean>; tabId: number | string; documentKey?: string; refresh?: number
  onDocumentLink?: OpenDocumentLink; archivePreview?: boolean
}) {
  const evaluation = useFormulaResults(body)
  return <ReferenceProvider body={body} documentKey={documentKey} onDocumentLink={onDocumentLink}
    refresh={refresh} disabled={archivePreview || body.schema_version !== 11}>
    <div className="reader-content">
      <DocumentBlocks blocks={[body['doc-root']]} root={{ tabId, reference: node => <ReferenceView node={node} /> }}
        evaluation={evaluation} onDocumentLink={onDocumentLink} archivePreview={archivePreview} />
    </div>
  </ReferenceProvider>
}
