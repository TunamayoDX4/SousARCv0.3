import { useEffect, useId, useRef, useState, type FormEvent } from 'react'
import { AuthInputError } from './api.ts'
import { externalApiOperations, externalApiRelations, externalApiRequest, verifyExternalApi, type ExternalApiOperation } from './externalApi.ts'

type Props = { bearer: string; setBearer: (bearer: string) => void; disabled: boolean }
type DocumentContext = { handle: string; revision?: string; tempId?: string }

function example(operation: ExternalApiOperation, context: DocumentContext, node: string) {
  let value: object
  switch (operation) {
    case 'search': value = { query: '' }; break
    case 'resolve': value = { url: '' }; break
    case 'create': value = {
      parent_handle: context.handle, request_id: crypto.randomUUID(), title: '',
      body: {
        schema_version: 1,
        'doc-root': {
          type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '本文' }, children: [],
        },
      },
    }; break
    case 'update': value = { request_id: crypto.randomUUID(), base_revision: context.revision ?? '', title: '' }; break
    case 'reserve': value = { request_id: crypto.randomUUID(), count: 1 }; break
    case 'edit': value = {
      request_id: crypto.randomUUID(), base_revision: context.revision ?? '',
      operations: [{
        op: 'insert', target: node || '対象のノードキー', position: 'after',
        node: { type: 'paragraph', key: context.tempId, children: [{ type: 'text', text: '追記するテキスト' }] },
      }],
    }; break
    default: return ''
  }
  return JSON.stringify(value, null, 2)
}

export function ExternalApiVerifier({ bearer, setBearer, disabled }: Props) {
  const id = useId()
  const [operation, setOperation] = useState<ExternalApiOperation>('search')
  const [document, setDocument] = useState<DocumentContext>({ handle: '' })
  const [node, setNode] = useState('')
  const [heading, setHeading] = useState('')
  const [locatorMode, setLocatorMode] = useState<'url' | 'key'>('url')
  const [format, setFormat] = useState('markdown')
  const [part, setPart] = useState('document')
  const [source, setSource] = useState(() => example('search', { handle: '' }, ''))
  const [pending, setPending] = useState(false)
  const [error, setError] = useState('')
  const [result, setResult] = useState<{ label: string; body: string }>()
  const request = useRef<AbortController>(null)
  const { method, path } = externalApiOperations[operation]
  const hasWriteExample = operation === 'create' || operation === 'update' || operation === 'edit'

  useEffect(() => () => request.current?.abort(), [])

  function select(next: ExternalApiOperation) {
    setOperation(next)
    setSource(example(next, document, node))
    setError('')
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (request.current || disabled) return
    setError('')
    const controller = new AbortController()
    request.current = controller
    setPending(true)
    try {
      const fields = new FormData(event.currentTarget)
      const text = (name: string) => fields.get(name)?.toString() ?? ''
      const params = externalApiRequest(operation, {
        handle: document.handle, node, heading, format, part,
        occurrence: text('occurrence'), relation: text('relation') || undefined, hops: text('hops'),
        include: fields.getAll('include').map(value => value.toString()), limit: text('limit'), cursor: text('cursor'),
        locator: {
          mode: locatorMode, value: text('locator'), kind: text('kind'),
          workshopKey: text('workshop_key'), bookKey: text('book_key'),
        },
      })
      const response = await verifyExternalApi(params, bearer, source, controller.signal)
      if (controller.signal.aborted) return
      const status = response.status === 0 ? 'リダイレクト応答' : `HTTP ${response.status}`
      setResult({ label: `${params.method} ${params.path} · ${status}`, body: response.body })
      const data = response.data
      if (!data) return
      const newHandle = operation === 'resolve' ? data.handle : operation === 'create' ? data.document_handle : undefined
      const revision = operation === 'handle' && data.document && typeof data.document === 'object' && 'revision' in data.document
        ? data.document.revision : data.revision
      if (typeof newHandle === 'string') {
        setDocument({ handle: newHandle, revision: typeof revision === 'string' ? revision : undefined })
        setNode('')
      }
      if ((operation === 'metadata' || operation === 'edit' || operation === 'handle' || operation === 'update') &&
        typeof revision === 'string') {
        setDocument(previous => ({ ...previous, revision, tempId: operation === 'edit' ? undefined : previous.tempId }))
      }
      if (operation === 'reserve' && Array.isArray(data.temp_ids) && typeof data.temp_ids[0] === 'string') {
        const [tempId] = data.temp_ids
        setDocument(previous => ({ ...previous, tempId }))
      }
    } catch (error) {
      if (!controller.signal.aborted) {
        setError(error instanceof AuthInputError ? error.message : 'リクエストを送信できませんでした。')
      }
    } finally {
      request.current = null
      if (!controller.signal.aborted) setPending(false)
    }
  }

  return <div className="external-api-verifier">
    <h4>HTTP 検証</h4>
    <form onSubmit={submit}>
      <fieldset disabled={disabled || pending}>
        <p><label>Bearer トークン <input type="password" autoComplete="off" spellCheck={false}
          value={bearer} required={method !== 'OPTIONS'} onChange={event => setBearer(event.currentTarget.value)} /></label></p>
        <p className="external-api-field"><label htmlFor={id + '-operation'}>操作</label>
          <select id={id + '-operation'} value={operation} onChange={event => select(event.currentTarget.value as ExternalApiOperation)}>
          {Object.entries(externalApiOperations).map(([value, { label }]) => <option key={value} value={value}>{label}</option>)}
        </select></p>
        {path.includes('{h}') && <p><label>文書ハンドル <input value={document.handle}
          autoComplete="off" spellCheck={false} required onChange={event => setDocument({ handle: event.currentTarget.value })} /></label></p>}
        {operation === 'locatorSsdf' && <>
          <p className="external-api-field"><label htmlFor={id + '-locator-mode'}>文書の指定方法</label>
            <select id={id + '-locator-mode'} value={locatorMode}
              onChange={event => setLocatorMode(event.currentTarget.value === 'key' ? 'key' : 'url')}>
              <option value="url">文書URL</option><option value="key">文書UUID</option>
            </select></p>
          <p><label>{locatorMode === 'url' ? '文書URL' : '文書UUID'} <input
            key={locatorMode} name="locator" autoComplete="off" spellCheck={false} required /></label></p>
          {locatorMode === 'key' && <>
            <p className="external-api-field"><label htmlFor={id + '-kind'}>文書種別（任意）</label>
              <select id={id + '-kind'} name="kind">
                <option value="">指定なし</option><option value="book">Book</option>
                <option value="page">Page</option><option value="tag">Tag</option>
              </select></p>
            <p><label>Workshop UUID（任意） <input name="workshop_key" autoComplete="off" spellCheck={false} /></label></p>
            <p><label>Book UUID（任意） <input name="book_key" autoComplete="off" spellCheck={false} /></label></p>
          </>}
        </>}
        {operation === 'relations' && <>
          <p className="external-api-field"><label htmlFor={id + '-relation'}>関係の種類</label>
            <select id={id + '-relation'} name="relation">
              {Object.entries(externalApiRelations).map(([value, label]) => <option key={value} value={value}>{label}</option>)}
            </select></p>
          <p><label>ホップ数（任意） <input name="hops" autoComplete="off" spellCheck={false} placeholder="3 または 2..=3" /></label></p>
          <p><label>取得件数（任意） <input name="limit" type="number" min={1} max={100} placeholder="25" /></label></p>
          <p><label>カーソル（任意） <input name="cursor" autoComplete="off" spellCheck={false} placeholder="next_cursor" /></label></p>
        </>}
        {(operation === 'relations' || operation === 'handle') && <div className="external-api-actions">
          <label><input type="checkbox" name="include" value="description" /> Markdown概要</label>
          <label><input type="checkbox" name="include" value="snippet" /> 本文の抜粋</label>
        </div>}
        {operation === 'nodes' && <p><label>見出し（任意） <input value={heading} onChange={event => setHeading(event.currentTarget.value)} /></label></p>}
        {operation === 'section' && <>
          <p><label>見出し <input value={heading} required onChange={event => setHeading(event.currentTarget.value)} /></label></p>
          <p><label>同名の節の出現順（任意） <input name="occurrence" type="number" min={1} placeholder="1" /></label></p>
        </>}
        {operation === 'export' && <div className="external-api-export">
          <p className="external-api-field"><label htmlFor={id + '-format'}>形式</label>
            <select id={id + '-format'} value={format} onChange={event => setFormat(event.currentTarget.value)}>
            <option value="markdown">Markdown</option><option value="html">HTML</option><option value="json">JSON</option>
          </select></p>
          <p className="external-api-field"><label htmlFor={id + '-part'}>出力範囲</label>
            <select id={id + '-part'} value={part} onChange={event => setPart(event.currentTarget.value)}>
            <option value="document">文書</option><option value="metadata">メタデータ</option><option value="node">ノード</option>
          </select></p>
        </div>}
        {(operation === 'node' || (operation === 'export' && part === 'node')) &&
          <p><label>ノードキー <input value={node} autoComplete="off" spellCheck={false} required
            onChange={event => setNode(event.currentTarget.value)} /></label></p>}
        {method !== 'GET' && method !== 'OPTIONS' && <>
          {operation === 'resolve' && <p>本文の <code>url</code> に文書URLを指定するか、<code>key</code> に文書UUIDを指定してください。</p>}
          {operation === 'create' && <p>指定した <code>parent_handle</code> の下に Page を作成します。</p>}
          {operation === 'update' && <p>更新は実際の文書に保存されます。対象ハンドルと変更内容を確認して送信してください。</p>}
          {operation === 'edit' && <p>編集は実際の文書に適用されます。対象ノードと更新内容を確認して送信してください。</p>}
          <p className="external-api-field"><label htmlFor={id + '-source'}>リクエスト本文（JSON）</label>
            <textarea id={id + '-source'} rows={operation === 'create' || operation === 'edit' ? 12 : 5} spellCheck={false} value={source}
              onChange={event => setSource(event.currentTarget.value)} required /></p>
          {hasWriteExample && <button type="button" className="external-api-secondary"
            onClick={() => setSource(example(operation, document, node))}>現在の文書情報で入力例を作成</button>}
        </>}
        <button>{operation === 'create' ? '作成を送信' : operation === 'update' ? '更新を送信'
          : operation === 'edit' ? '編集を送信' : operation === 'reserve' ? '予約を送信' : 'リクエストを送信'}</button>
      </fieldset>
    </form>
    {pending && <p role="status">応答を待っています。</p>}
    {error && <p role="alert">{error}</p>}
    {result && <div className="external-api-result" role="group" aria-label="HTTP 応答">
      <p role="status">{result.label}</p>
      {result.body && <pre tabIndex={0}>{result.body}</pre>}
    </div>}
  </div>
}
