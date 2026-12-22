import { useId, useLayoutEffect, useRef, useState, type FormEvent } from 'react'
import { AuthInputError, type VerifierProtocol } from './api.ts'
import {
  batchExportExample, batchExportHint, externalApiDefinition, externalApiOperations, externalApiRequest,
  fieldValue, verifyExternalApi, visibleFields, type DocumentContext, type ExternalApiOperation, type FieldValues,
} from './externalApi.ts'
import { callMcpTool, listMcpTools, mcpReadExample, mcpSessionChange, mcpSessionExample, requestMcpResource, type McpTool, type ResourceMethod } from './mcpVerifier.ts'
import { isObject, parseJson, readVerifierSession, redactBearer, responseStatus, type VerifierSession } from './verifierTransport.ts'
import './external-api-verifier.css'

const defaultProtocols = ['http'] as const
const protocolLabels = { http: 'HTTP', mcp: 'MCP' } satisfies Record<VerifierProtocol, string>
type VerifierProps = { bearer: string; disabled: boolean }
type Props = VerifierProps & { setBearer: (bearer: string) => void; protocols?: readonly VerifierProtocol[] }
type SessionProps = VerifierProps & { session: VerifierSession; setSession: (session: VerifierSession) => void }
type Result = { label: string; body: string; text?: string; image?: Blob; index?: { total: string; nextCursor?: string } }

export function ExternalApiVerifier({ bearer, setBearer, disabled, protocols = defaultProtocols }: Props) {
  const id = useId()
  const [selection, setSelection] = useState<VerifierProtocol | undefined>(protocols[0])
  const protocol = selection && protocols.includes(selection) ? selection : protocols[0]
  if (selection !== protocol) setSelection(protocol)

  // Reset the forms when a token changes without using the secret as a React key.
  const [credential, setCredential] = useState({ bearer, generation: 0 })
  if (credential.bearer !== bearer) setCredential({ bearer, generation: credential.generation + 1 })
  if (!protocol) return null

  return <div className="external-api-verifier">
    <div className="external-api-field">
      <label htmlFor={`${id}-protocol`}>検証方式</label>
      <select id={`${id}-protocol`} value={protocol} disabled={disabled} onChange={event => setSelection(event.currentTarget.value as VerifierProtocol)}>
        {protocols.map(value => <option key={value} value={value}>{protocolLabels[value]}</option>)}
      </select>
    </div>
    <label className="external-api-field">Bearer トークン <input type="password" autoComplete="off" spellCheck={false}
      value={bearer} disabled={disabled} onChange={event => setBearer(event.currentTarget.value)} /></label>
    <Verifier key={credential.generation} protocol={protocol} bearer={bearer} disabled={disabled} />
  </div>
}

function Verifier({ protocol, ...props }: VerifierProps & { protocol: VerifierProtocol }) {
  const [session, setSession] = useState<VerifierSession>({ code: '' })
  return protocol === 'http'
    ? <HttpVerifier {...props} session={session} setSession={setSession} />
    : <McpVerifier {...props} session={session} setSession={setSession} />
}

function useVerifierRequest(disabled: boolean) {
  const request = useRef<AbortController>(null)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState('')
  useLayoutEffect(() => () => request.current?.abort(), [])

  async function run<T>(send: (signal: AbortSignal) => Promise<T>, receive: (response: T) => void) {
    if (request.current || disabled) return
    const controller = new AbortController()
    request.current = controller
    setError('')
    setPending(true)
    try {
      const response = await send(controller.signal)
      if (!controller.signal.aborted) receive(response)
    } catch (error) {
      if (!controller.signal.aborted) {
        setError(error instanceof AuthInputError ? error.message : 'リクエストを送信できませんでした。')
      }
    } finally {
      request.current = null
      if (!controller.signal.aborted) setPending(false)
    }
  }

  return { pending, error, run, clearError: () => setError('') }
}

function ImagePreview({ image }: { image: Blob }) {
  const ref = useRef<HTMLImageElement>(null)
  useLayoutEffect(() => {
    const url = URL.createObjectURL(image)
    if (ref.current) ref.current.src = url
    return () => URL.revokeObjectURL(url)
  }, [image])
  return <img ref={ref} alt="取得した画像" />
}

function VerifierResult({ protocol, pending, error, result }: { protocol: VerifierProtocol; pending: boolean; error: string; result?: Result }) {
  return <>
    {pending && <p role="status">応答を待っています。</p>}
    {error && <p role="alert">{error}</p>}
    {result && <div className="external-api-result" role="group" aria-label={`${protocolLabels[protocol]} 応答`}>
      <p role="status">{result.label}</p>
      {result.image && <ImagePreview image={result.image} />}
      {result.index && <p>見出しは全 {result.index.total} 件です。
        {result.index.nextCursor && <> 次のページのカーソル <code>{result.index.nextCursor}</code></>}
      </p>}
      {result.text ? <>
        <pre tabIndex={0} aria-label="ツールのテキスト出力">{result.text}</pre>
        <details open>
          <summary>JSON-RPC 応答</summary>
          <pre tabIndex={0}>{result.body}</pre>
        </details>
      </> : result.body && <pre tabIndex={0}>{result.body}</pre>}
    </div>}
  </>
}

function example(operation: ExternalApiOperation, document: DocumentContext, values: FieldValues, session: VerifierSession) {
  const body = externalApiDefinition(operation).body
  return body ? JSON.stringify(body.example(document, values, session), null, 2) : ''
}

function withCursorRevision(source: string, revision?: number) {
  const args = parseJson(source)
  return revision !== undefined && isObject(args)
    ? JSON.stringify({ ...args, base_revision: revision }, null, 2)
    : source
}

function SessionRevision({ revision }: { revision?: number }) {
  return revision === undefined ? null : <p>セッションの現在の revision <code>{revision}</code></p>
}

function HttpVerifier({ bearer, disabled, session, setSession }: SessionProps) {
  const id = useId()
  const [operation, setOperation] = useState<ExternalApiOperation>('search')
  const [document, setDocument] = useState<DocumentContext>({ handle: '' })
  const [values, setValues] = useState<FieldValues>({})
  const [source, setSource] = useState(() => example('search', { handle: '' }, {}, session))
  const [result, setResult] = useState<Result>()
  const { pending, error, run, clearError } = useVerifierRequest(disabled)
  const definition = externalApiDefinition(operation)
  const fields = { ...values, handle: document.handle, sessionCode: session.code }
  const preview = externalApiRequest(operation, fields, true)

  function changeField(name: string, value: FieldValues[string]) {
    if (name === 'handle' && typeof value === 'string') setDocument({ handle: value })
    else if (name === 'sessionCode' && typeof value === 'string') setSession({ code: value })
    else {
      const next = { ...values, [name]: value }
      if (name === 'format' && value === 'annotated' && next.part === 'metadata') next.part = 'document'
      for (const field of definition.fields ?? []) {
        if (field.remember) continue
        if (field.when?.field === name && field.when.value !== value) delete next[field.name]
        if (field.visible && !field.visible(next)) delete next[field.name]
      }
      setValues(next)
    }
  }

  function select(next: ExternalApiOperation) {
    const nextFields = externalApiDefinition(next).fields ?? []
    setValues(previous => {
      const retained = { ...previous }
      delete retained.cursor
      for (const field of definition.fields ?? []) {
        if (!field.remember && !nextFields.some(candidate => candidate.name === field.name)) delete retained[field.name]
      }
      return retained
    })
    if (result?.image) setResult(undefined)
    setOperation(next)
    setSource(example(next, document, fields, session))
    clearError()
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (result?.image) setResult(undefined)
    void run(async signal => {
      const request = externalApiRequest(operation, fields)
      return { request, response: await verifyExternalApi(request, bearer, definition.body ? source : undefined, signal) }
    }, ({ request, response }) => {
      const target = redactBearer(`${request.method} ${request.path}`, bearer)
      setResult({ label: `${target} · ${responseStatus(response.status)}`, body: response.body, index: response.index, image: response.image })
      if (definition.sessionResult === 'closed' && response.status >= 200 && response.status < 300) setSession({ code: '' })
      if (definition.sessionResult === 'state') {
        const updated = readVerifierSession(response.data, bearer)
        if (updated && (operation === 'createSession' || updated.code === session.code.trim())) {
          setSession(updated)
          if (operation === 'moveCursor') setSource(source => withCursorRevision(source, updated.revision))
        }
      }
      if (!response.data || !definition.onSuccess) return
      const updated = definition.onSuccess(document, response.data)
      // An echoed credential must not populate a reusable handle, revision or ID.
      const safe = (value?: string) => value && redactBearer(value, bearer) === value ? value : undefined
      if (updated.clearNode) setValues(previous => ({ ...previous, node: undefined }))
      if (updated === document) return
      setDocument({ handle: safe(updated.handle) ?? '', revision: safe(updated.revision), tempId: safe(updated.tempId) })
    })
  }

  return <>
    <form onSubmit={submit}>
      <fieldset disabled={disabled || pending}>
        <div className="external-api-field">
          <label htmlFor={`${id}-operation`}>操作</label>
          <select id={`${id}-operation`} value={operation} onChange={event => select(event.currentTarget.value as ExternalApiOperation)}>
            {Object.entries(externalApiOperations).map(([value, { label }]) => <option key={value} value={value}>{label}</option>)}
          </select>
        </div>
        {visibleFields(definition, fields).map(field => {
          const current = fieldValue(field, fields)
          const value = typeof current === 'string' ? current : ''
          if (field.kind === 'checkboxes') {
            const checked = typeof current === 'string' ? [] : current
            return <div key={field.name} className="external-api-actions" role="group" aria-label={field.label}>
              {Object.entries(field.choices).map(([option, label]) => <label key={option}>
                <input type="checkbox" checked={checked.includes(option)} onChange={event => {
                  const selected = event.currentTarget.checked
                  changeField(field.name, Object.keys(field.choices).filter(value => value === option ? selected : checked.includes(value)))
                }} /> {label}
              </label>)}
            </div>
          }
          const fieldId = `${id}-${field.name}`
          return <div key={field.name} className="external-api-field">
            <label htmlFor={fieldId}>{field.label}</label>
            {field.kind === 'select'
              ? <select id={fieldId} value={value} onChange={event => changeField(field.name, event.currentTarget.value)}>
                {Object.entries(field.choices).map(([key, label]) => <option key={key} value={key}
                  disabled={field.name === 'part' && key === 'metadata' && values.format === 'annotated'}>{label}</option>)}
              </select>
              : <input id={fieldId} value={value} required={field.required} autoComplete="off" spellCheck={false}
                type={field.kind === 'number' ? 'number' : 'text'}
                min={field.kind === 'number' ? field.min : undefined} max={field.kind === 'number' ? field.max : undefined}
                placeholder={'placeholder' in field ? field.placeholder : undefined}
                onChange={event => changeField(field.name, event.currentTarget.value)} />}
          </div>
        })}
        {definition.fields?.some(field => field.name === 'sessionCode') && <SessionRevision revision={session.revision} />}
        {definition.body && <>
          {definition.body.hint && <p>{definition.body.hint}</p>}
          <div className="external-api-field">
            <label htmlFor={id}>リクエスト本文（JSON）</label>
            <textarea id={id} rows={definition.body.rows ?? 5} spellCheck={false} value={source}
              onChange={event => setSource(event.currentTarget.value)} required />
          </div>
          {definition.body.refreshExample && <button type="button" className="external-api-secondary"
            onClick={() => setSource(example(operation, document, fields, session))}>
            {definition.body.refreshLabel ?? '現在の文書情報で入力例を作成'}
          </button>}
        </>}
        <p className="external-api-request-preview"><code>{redactBearer(`${preview.method} ${preview.path}`, bearer)}</code></p>
        <button type="submit">{definition.submitLabel ?? 'リクエストを送信'}</button>
      </fieldset>
    </form>
    <VerifierResult protocol="http" pending={pending} error={error} result={result} />
  </>
}

function McpVerifier({ bearer, disabled, session, setSession }: SessionProps) {
  const id = useId()
  const [connection, setConnection] = useState<Awaited<ReturnType<typeof listMcpTools>>['connection']>()
  const [uri, setUri] = useState('')
  const [selected, setSelected] = useState(0)
  const [source, setSource] = useState('{}')
  const [result, setResult] = useState<Result>()
  const { pending, error, run, clearError } = useVerifierRequest(disabled)
  const tool = connection?.tools[selected]
  const sessionExample = tool && mcpSessionExample(tool, session)
  const annotated = tool && mcpReadExample(tool, session, 'annotated')
  const jsonMarkdown = tool && mcpReadExample(tool, session, 'json_markdown')

  function toolExample(tool: McpTool, uri: string) {
    const args = tool.name === 'asset_get' ? { uri, variant: 'vision' }
      : tool.name === 'get_documents' ? batchExportExample()
      : mcpReadExample(tool, session) ?? mcpSessionExample(tool, session) ?? {}
    return JSON.stringify(args, null, 2)
  }

  function discover() {
    void run(signal => {
      setConnection(undefined)
      setUri('')
      setSelected(0)
      setSource('{}')
      setResult(undefined)
      return listMcpTools(bearer, signal)
    }, ({ connection, response }) => {
      setConnection(connection)
      const first = connection?.tools[0]
      if (first) setSource(toolExample(first, ''))
      setResult({ label: response.label, body: response.body })
    })
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!tool || !connection) return
    if (result?.image) setResult(undefined)
    void run(signal => callMcpTool(bearer, signal, connection.version, tool, source),
      ({ label, body, text, image, args, result }) => {
        setResult({ label, body, text, image })
        const updated = mcpSessionChange(tool, session, args, result, bearer)
        if (!updated) return
        setSession(updated)
        if (tool.name === 'move_cursor') setSource(source => withCursorRevision(source, updated.revision))
      })
  }

  function resource(method: ResourceMethod) {
    if (!connection?.resources) return
    setResult(undefined)
    void run(signal => requestMcpResource(bearer, signal, connection.version, method, uri),
      ({ label, body, image }) => setResult({ label, body, image }))
  }

  return <>
    <div><button type="button" disabled={disabled || pending} onClick={discover}>ツール一覧を取得</button></div>
    {connection && !tool && <p>利用できるツールがありません。</p>}
    {connection && tool && <form onSubmit={submit}>
      <fieldset disabled={disabled || pending}>
        <div className="external-api-field">
          <label htmlFor={`${id}-tool`}>ツール</label>
          <select id={`${id}-tool`} value={selected} onChange={event => {
            const index = Number(event.currentTarget.value)
            const next = connection.tools[index]
            setSelected(index)
            setSource(toolExample(next, uri))
            setResult(undefined)
            clearError()
          }}>
            {connection.tools.map(({ name }, index) => <option value={index} key={index}>{redactBearer(name, bearer)}</option>)}
          </select>
        </div>
        {tool.description && <p>{redactBearer(tool.description, bearer)}</p>}
        {tool.name === 'get_documents' && <p>{batchExportHint}</p>}
        {tool.name === 'search' && <p>既定では原文を検索します。計算と参照を反映するには <code>"resolution": "resolved"</code> を追加します。</p>}
        {annotated && <p>Markdown・HTML・平文・annotated・json_markdown は既定で計算と参照を反映します。
          原文を読むには <code>"resolution": "source"</code> を追加します。JSON は原文の構造を返します。</p>}
        <details className="external-api-result" open>
          <summary>入力スキーマ</summary>
          <pre tabIndex={0}>{redactBearer(JSON.stringify(tool.inputSchema, null, 2), bearer)}</pre>
        </details>
        {session.code && sessionExample && <>
          <p>閲覧セッションコード <code>{redactBearer(session.code, bearer)}</code></p>
          <SessionRevision revision={session.revision} />
        </>}
        <div className="external-api-field">
          <label htmlFor={`${id}-arguments`}>引数（JSON）</label>
          <textarea id={`${id}-arguments`} rows={6} spellCheck={false} value={source} required
            onChange={event => setSource(event.currentTarget.value)} />
        </div>
        {jsonMarkdown && <button type="button" className="external-api-secondary"
          onClick={() => setSource(JSON.stringify(jsonMarkdown, null, 2))}>json_markdown の入力例を作成</button>}
        {annotated && <button type="button" className="external-api-secondary"
          onClick={() => setSource(JSON.stringify(annotated, null, 2))}>annotated の入力例を作成</button>}
        {sessionExample && <button type="button" className="external-api-secondary"
          onClick={() => setSource(JSON.stringify(sessionExample, null, 2))}>閲覧セッションの入力例を作成</button>}
        <button type="submit">ツールを実行</button>
      </fieldset>
    </form>}
    {connection && (connection.resources
      ? <fieldset disabled={disabled || pending}>
        <legend>画像リソース</legend>
        <p>一覧は空です。annotated の応答から resource_link の URI を貼り付けると、resources/read で画像を取得できます。
          原本を取得するには、ツールで asset_get を選び、variant を stored に変更してください。</p>
        <label className="external-api-field">リソース URI
          <input autoComplete="off" spellCheck={false} placeholder="sousarc://documents/…" value={uri}
            onChange={event => setUri(event.currentTarget.value)} />
        </label>
        <div className="external-api-actions">
          <button type="button" onClick={() => resource('resources/list')}>resources/list</button>
          <button type="button" disabled={!uri.trim()} onClick={() => resource('resources/read')}>resources/read</button>
        </div>
      </fieldset>
      : <p>この接続では画像リソースを利用できません。</p>)}
    <VerifierResult protocol="mcp" pending={pending} error={error} result={result} />
  </>
}
