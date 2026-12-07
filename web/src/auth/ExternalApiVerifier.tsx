import { useId, useLayoutEffect, useRef, useState, type FormEvent } from 'react'
import { AuthInputError, type VerifierProtocol } from './api.ts'
import { externalApiDefinition, externalApiOperations, externalApiRequest, fieldValue, verifyExternalApi, visibleFields, type DocumentContext, type ExternalApiOperation, type FieldValues } from './externalApi.ts'
import { callMcpTool, listMcpTools } from './mcpVerifier.ts'
import { redactBearer, responseStatus } from './verifierTransport.ts'
import './external-api-verifier.css'

const defaultProtocols = ['http'] as const
const protocolLabels = { http: 'HTTP', mcp: 'MCP' } satisfies Record<VerifierProtocol, string>
type VerifierProps = { bearer: string; disabled: boolean }
type Props = VerifierProps & { setBearer: (bearer: string) => void; protocols?: readonly VerifierProtocol[] }
type Result = { label: string; body: string }

export function ExternalApiVerifier({ bearer, setBearer, disabled, protocols = defaultProtocols }: Props) {
  const id = useId()
  const [selection, setSelection] = useState<VerifierProtocol | undefined>(protocols[0])
  const protocol = selection && protocols.includes(selection) ? selection : protocols[0]
  if (selection !== protocol) setSelection(protocol)

  // Reset the forms when a token changes without using the secret as a React key.
  const [credential, setCredential] = useState({ bearer, generation: 0 })
  if (credential.bearer !== bearer) setCredential({ bearer, generation: credential.generation + 1 })
  if (!protocol) return null

  const key = `${protocol}-${credential.generation}`
  return <div className="external-api-verifier">
    <div className="external-api-field">
      <label htmlFor={`${id}-protocol`}>検証方式</label>
      <select id={`${id}-protocol`} value={protocol} disabled={disabled} onChange={event => setSelection(event.currentTarget.value as VerifierProtocol)}>
        {protocols.map(value => <option key={value} value={value}>{protocolLabels[value]}</option>)}
      </select>
    </div>
    <h4>{protocolLabels[protocol]} 検証</h4>
    <label className="external-api-field">Bearer トークン <input type="password" autoComplete="off" spellCheck={false}
      value={bearer} disabled={disabled} onChange={event => setBearer(event.currentTarget.value)} /></label>
    {protocol === 'http'
      ? <HttpVerifier key={key} bearer={bearer} disabled={disabled} />
      : <McpVerifier key={key} bearer={bearer} disabled={disabled} />}
  </div>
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

function VerifierResult({ protocol, pending, error, result }: { protocol: VerifierProtocol; pending: boolean; error: string; result?: Result }) {
  return <>
    {pending && <p role="status">応答を待っています。</p>}
    {error && <p role="alert">{error}</p>}
    {result && <div className="external-api-result" role="group" aria-label={`${protocolLabels[protocol]} 応答`}>
      <p role="status">{result.label}</p>
      {result.body && <pre tabIndex={0}>{result.body}</pre>}
    </div>}
  </>
}

function example(operation: ExternalApiOperation, document: DocumentContext, values: FieldValues) {
  const body = externalApiDefinition(operation).body
  return body ? JSON.stringify(body.example(document, values), null, 2) : ''
}

function HttpVerifier({ bearer, disabled }: VerifierProps) {
  const id = useId()
  const [operation, setOperation] = useState<ExternalApiOperation>('search')
  const [document, setDocument] = useState<DocumentContext>({ handle: '' })
  const [values, setValues] = useState<FieldValues>({})
  const [source, setSource] = useState(() => example('search', { handle: '' }, {}))
  const [result, setResult] = useState<Result>()
  const { pending, error, run, clearError } = useVerifierRequest(disabled)
  const definition = externalApiDefinition(operation)
  const fields = { ...values, handle: document.handle }
  const preview = externalApiRequest(operation, fields, true)

  function changeField(name: string, value: FieldValues[string]) {
    if (name === 'handle' && typeof value === 'string') setDocument({ handle: value })
    else {
      const next = { ...values, [name]: value }
      for (const field of definition.fields ?? []) {
        if (field.when?.field === name && field.when.value !== value && !field.remember) delete next[field.name]
      }
      setValues(next)
    }
  }

  function select(next: ExternalApiOperation) {
    const nextFields = externalApiDefinition(next).fields ?? []
    setValues(previous => {
      const retained = { ...previous }
      for (const field of definition.fields ?? []) {
        if (!field.remember && !nextFields.some(candidate => candidate.name === field.name)) delete retained[field.name]
      }
      return retained
    })
    setOperation(next)
    setSource(example(next, document, fields))
    clearError()
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    void run(async signal => {
      const request = externalApiRequest(operation, fields)
      return { request, response: await verifyExternalApi(request, bearer, definition.body ? source : undefined, signal) }
    }, ({ request, response }) => {
      const target = redactBearer(`${request.method} ${request.path}`, bearer)
      setResult({ label: `${target} · ${responseStatus(response.status)}`, body: response.body })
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
                {Object.entries(field.choices).map(([key, label]) => <option key={key} value={key}>{label}</option>)}
              </select>
              : <input id={fieldId} value={value} required={field.required} autoComplete="off" spellCheck={false}
                type={field.kind === 'number' ? 'number' : 'text'}
                min={field.kind === 'number' ? field.min : undefined} max={field.kind === 'number' ? field.max : undefined}
                placeholder={'placeholder' in field ? field.placeholder : undefined}
                onChange={event => changeField(field.name, event.currentTarget.value)} />}
          </div>
        })}
        {definition.body && <>
          {definition.body.hint && <p>{definition.body.hint}</p>}
          <div className="external-api-field">
            <label htmlFor={id}>リクエスト本文（JSON）</label>
            <textarea id={id} rows={definition.body.rows ?? 5} spellCheck={false} value={source}
              onChange={event => setSource(event.currentTarget.value)} required />
          </div>
          {definition.body.refreshExample && <button type="button" className="external-api-secondary"
            onClick={() => setSource(example(operation, document, fields))}>現在の文書情報で入力例を作成</button>}
        </>}
        <p className="external-api-request-preview"><code>{redactBearer(`${preview.method} ${preview.path}`, bearer)}</code></p>
        <button type="submit">{definition.submitLabel ?? 'リクエストを送信'}</button>
      </fieldset>
    </form>
    <VerifierResult protocol="http" pending={pending} error={error} result={result} />
  </>
}

function McpVerifier({ bearer, disabled }: VerifierProps) {
  const id = useId()
  const [connection, setConnection] = useState<Awaited<ReturnType<typeof listMcpTools>>['connection']>()
  const [selected, setSelected] = useState(0)
  const [source, setSource] = useState('{}')
  const [result, setResult] = useState<Result>()
  const { pending, error, run, clearError } = useVerifierRequest(disabled)
  const tool = connection?.tools[selected]

  function discover() {
    void run(signal => {
      setConnection(undefined)
      setSelected(0)
      setSource('{}')
      setResult(undefined)
      return listMcpTools(bearer, signal)
    }, ({ connection, response }) => {
      setConnection(connection)
      setResult({ label: response.label, body: response.body })
    })
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!tool || !connection) return
    void run(signal => callMcpTool(bearer, signal, connection.version, tool, source),
      ({ label, body }) => setResult({ label, body }))
  }

  return <>
    <div><button type="button" disabled={disabled || pending} onClick={discover}>ツール一覧を取得</button></div>
    {connection && !tool && <p>利用できるツールがありません。</p>}
    {connection && tool && <form onSubmit={submit}>
      <fieldset disabled={disabled || pending}>
        <div className="external-api-field">
          <label htmlFor={`${id}-tool`}>ツール</label>
          <select id={`${id}-tool`} value={selected} onChange={event => {
            setSelected(Number(event.currentTarget.value))
            setSource('{}')
            setResult(undefined)
            clearError()
          }}>
            {connection.tools.map(({ name }, index) => <option value={index} key={index}>{redactBearer(name, bearer)}</option>)}
          </select>
        </div>
        {tool.description && <p>{redactBearer(tool.description, bearer)}</p>}
        <details className="external-api-result" open>
          <summary>入力スキーマ</summary>
          <pre tabIndex={0}>{redactBearer(JSON.stringify(tool.inputSchema, null, 2), bearer)}</pre>
        </details>
        <div className="external-api-field">
          <label htmlFor={`${id}-arguments`}>引数（JSON）</label>
          <textarea id={`${id}-arguments`} rows={6} spellCheck={false} value={source} required
            onChange={event => setSource(event.currentTarget.value)} />
        </div>
        <button type="submit">ツールを実行</button>
      </fieldset>
    </form>}
    <VerifierResult protocol="mcp" pending={pending} error={error} result={result} />
  </>
}
