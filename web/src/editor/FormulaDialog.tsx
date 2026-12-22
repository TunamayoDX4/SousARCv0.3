import { useMemo, useState } from 'react'
import { FormulaForm, type FormulaActions } from './FormulaForm.tsx'
import { dataPoint, locationLabel } from '../functions/references.ts'
import { useFormulaResults } from '../functions/useFormulaResults.ts'
import { tablesIn } from '../functions/values.ts'
import { renderInline } from '../reader/DocumentContent.tsx'
import { ReferenceView } from '../references/ReferenceView.tsx'
import type { EditableBody } from '../reader/types.ts'
import type { BodyRequest } from './bodyFunctions.ts'
import { BodyFormulaDialog } from './BodyFormulaDialog.tsx'
import { docToBody, readInline } from './adapter.ts'
import { applyFunction, type FunctionRequest } from './functionCells.ts'

export function FormulaDialog({ request, ...actions }: FormulaActions & { request: FunctionRequest | BodyRequest }) {
  const body = useMemo(() => docToBody(request.state.doc), [request])
  return 'cell' in request ? <CellFormulaDialog {...actions} body={body} request={request} /> :
    <BodyFormulaDialog {...actions} body={body} request={request} />
}

function CellFormulaDialog({ request, body, close, apply }: FormulaActions & { request: FunctionRequest; body: EditableBody }) {
  const owner = useMemo(() => tablesIn(body).find(t => t.header.metadata.key === request.tableKey)!, [body, request])
  const original = request.source?.replace(/\r\n?/g, '\n')
  const [source, setSource] = useState(original ?? '')
  const key: string = request.cell.attrs.key
  const preview = useFormulaResults(source.trim() ? body : undefined, key, source)
  const result = preview.results?.[key]
  const version = preview.languageVersion
  const invalid = !version || !result || result.kind === 'error' || result.kind === 'blocks' || original === source
  const replacing = request.source === undefined && request.cell.content.size > 0
  return <FormulaForm title={request.source === undefined ? '関数セルに切り替え' : '式を編集'}
    request={request} body={body} current={key} preview={preview} source={source} setSource={setSource}
    close={close} submit={invalid ? undefined : () => apply(applyFunction(source, version))}
    replacing={replacing && renderInline(readInline(request.cell), node => <ReferenceView node={node} preview />)}>
    <div className="formula-target">{locationLabel(dataPoint(owner.header, request.slot))}</div>
  </FormulaForm>
}
