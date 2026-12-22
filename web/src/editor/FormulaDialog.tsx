import { useEffect, useMemo, useState } from 'react'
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
import { applyFunction, cellTrial, sameInput, type FunctionRequest } from './functionCells.ts'

export function FormulaDialog({ request, ...actions }: FormulaActions & { request: FunctionRequest | BodyRequest }) {
  useEffect(() => {
    window.addEventListener('sousarc-session-expired', actions.close)
    return () => window.removeEventListener('sousarc-session-expired', actions.close)
  }, [actions.close])
  const body = useMemo(() => docToBody(request.state.doc), [request])
  return 'cell' in request ? <CellFormulaDialog {...actions} body={body} request={request} /> :
    <BodyFormulaDialog {...actions} body={body} request={request} />
}

function CellFormulaDialog({ request, body, close, apply, context }: FormulaActions & { request: FunctionRequest; body: EditableBody }) {
  const owner = useMemo(() => tablesIn(body).find(t => t.header.metadata.key === request.tableKey)!, [body, request])
  const original = request.source?.replace(/\r\n?/g, '\n')
  const [text, setSource] = useState(original ?? '')
  // A textarea exposes LF even when the stored expression uses CRLF.
  // Preview and commit the original source when only the input changed.
  const source = request.source !== undefined && text === original ? request.source : text
  const [external, setExternal] = useState(request.input)
  const trial = useMemo(() => external || request.input ? cellTrial(request, external) : body, [body, request, external])
  const key: string = request.cell.attrs.key
  const preview = useFormulaResults(source.trim() ? trial : undefined, key, source)
  const result = preview.results?.[key]
  const version = preview.languageVersion
  const invalid = !trial || preview.failed || !version || (external && version !== 4) ||
    !result || result.kind === 'error' || result.kind === 'blocks' || (original === text && sameInput(external, request.input))
  const replacing = request.source === undefined && request.cell.content.size > 0
  return <FormulaForm title={request.source === undefined ? '関数セルに切り替え' : '式を編集'}
    request={request} body={body} current={key} preview={preview} source={source} setSource={setSource}
    context={context} external={external} setExternal={(value, initial) => {
      setExternal(value)
      if (initial) setSource(initial)
    }} issue={!trial ? '参照は外部入力を含めて1文書512個までです。' : undefined}
    close={close} submit={invalid ? undefined : () => apply(applyFunction(source, version, external))}
    replacing={replacing && renderInline(readInline(request.cell), node => <ReferenceView node={node} preview />)}>
    <div className="formula-target">{locationLabel(dataPoint(owner.header, request.slot))}</div>
  </FormulaForm>
}
