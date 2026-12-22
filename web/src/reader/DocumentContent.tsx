import { hasExternalFormulaInputs } from '../functions/values.ts'
import { useFormulaResults } from '../functions/useFormulaResults.ts'
import { ReferenceProvider, ReferenceView } from '../references/ReferenceView.tsx'
import { DocumentBlocks } from './DocumentBlocks.tsx'
import type { OpenDocumentLink } from './documentLink.ts'
import type { BlockNode, DocumentBody } from './types.ts'

export { FormulaContent, renderInline } from './DocumentBlocks.tsx'

type Props = {
  body: DocumentBody<boolean>; tabId: number | string; documentKey?: string; refresh?: number
  onDocumentLink?: OpenDocumentLink; archivePreview?: boolean
  /** Limit rendering, but evaluate formula cells and references against the entire draft. */
  previewBlocks?: BlockNode<boolean>[]
}

export function DocumentContent(props: Props) {
  const { body, documentKey, onDocumentLink, refresh, archivePreview } = props
  return <ReferenceProvider body={body} documentKey={documentKey} onDocumentLink={onDocumentLink}
    refresh={refresh} disabled={archivePreview || body.schema_version < 11}>
    <Content {...props} />
  </ReferenceProvider>
}

function Content({ body, tabId, previewBlocks, onDocumentLink, archivePreview }: Props) {
  const showSources = archivePreview && hasExternalFormulaInputs(body)
  const evaluation = useFormulaResults(showSources ? undefined : body)
  return <div className="reader-content">
    {showSources && <p>外部入力を含むため、式を表示しています。適用後に参照先を確認して計算します。</p>}
    <DocumentBlocks blocks={previewBlocks ?? [body['doc-root']]}
      root={{ tabId, inspectable: !previewBlocks && !archivePreview,
        reference: node => <ReferenceView node={node} preview={!!previewBlocks} /> }}
      evaluation={showSources ? 'source' : evaluation} onDocumentLink={onDocumentLink} archivePreview={archivePreview} />
  </div>
}
