import { apiPath } from '../publicPath.ts'
import { bearerToken, isImageType, isObject, jsonObject, parseJson, readVerifierSession, redactBearer, responseContentType, responseStatus, verifierFetch, type VerifierSession } from './verifierTransport.ts'

const versions = ['2025-11-25', '2025-06-18'] as const
type Version = (typeof versions)[number]
export type ResourceMethod = 'resources/list' | 'resources/read'
type Operation = ResourceMethod | 'initialize' | 'notifications/initialized' | 'tools/list' | 'tools/call'
type Exchange = { label: string; body: string; image?: Blob; result?: Record<string, unknown> }
export type McpTool = { name: string; description?: string; inputSchema: Record<string, unknown> }

function isTool(value: unknown): value is McpTool {
  return isObject(value) && typeof value.name === 'string' && value.name.length > 0 && isObject(value.inputSchema)
    && (value.description === undefined || typeof value.description === 'string')
}

async function readSseResponse(response: Response, id: string, signal: AbortSignal) {
  if (!response.body) return ''
  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader()
  const cancel = () => { void reader.cancel().catch(() => {}) }
  let buffer = ''
  let data: string[] = []
  signal.addEventListener('abort', cancel, { once: true })
  try {
    while (true) {
      const { value, done } = await reader.read()
      buffer += value ?? ''
      let end = buffer.search(/[\r\n]/)
      while (end !== -1 && (done || buffer[end] !== '\r' || end < buffer.length - 1)) {
        const line = buffer.slice(0, end)
        buffer = buffer.slice(end + (buffer.startsWith('\r\n', end) ? 2 : 1))
        if (line.startsWith('data:')) data.push(line.slice(5).replace(/^ /, ''))
        if (line === '') {
          const message = data.join('\n')
          const json = parseJson(message)
          if (isObject(json) && json.id === id && ('result' in json || 'error' in json)) return message
          data = []
        }
        end = buffer.search(/[\r\n]/)
      }
      if (done) return ''
    }
  } finally {
    signal.removeEventListener('abort', cancel)
    cancel()
  }
}

function imageBlock(result: Record<string, unknown>, method: Operation) {
  const resource = method === 'resources/read'
  const blocks = resource ? result.contents : result.content
  const block = Array.isArray(blocks) && blocks.length === 1 ? blocks[0] : undefined
  if (!isObject(block) || !isImageType(block.mimeType) || (!resource && block.type !== 'image')) return
  const encoded = resource ? block.blob : block.data
  if (typeof encoded !== 'string' || !encoded) return
  try {
    const binary = atob(encoded)
    const bytes = new Uint8Array(binary.length)
    for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i)
    return new Blob([bytes], { type: block.mimeType })
  } catch {
    return undefined
  }
}

async function post(method: Operation, token: string, signal: AbortSignal, version?: Version, params?: object): Promise<Exchange> {
  signal.throwIfAborted()
  const id = method === 'notifications/initialized' ? undefined : crypto.randomUUID()
  const headers: Record<string, string> = {
    Authorization: 'Bearer ' + token, Accept: 'application/json, text/event-stream', 'Content-Type': 'application/json',
  }
  if (version) headers['MCP-Protocol-Version'] = version
  const response = await verifierFetch(apiPath('/mcp'), {
    method: 'POST', headers, signal, body: JSON.stringify({ jsonrpc: '2.0', id, method, params }),
  })
  signal.throwIfAborted()
  const raw = id && response.ok && responseContentType(response) === 'text/event-stream'
    ? await readSseResponse(response, id, signal) : await response.text()
  signal.throwIfAborted()
  const expectsImage = method === 'resources/read' || (method === 'tools/call' && isObject(params) && params.name === 'asset_get')
  const envelope = parseJson(raw)
  // Never retain encoded image bytes in a displayed exchange, even on an error or mismatched ID.
  let masked = false
  const display = envelope === undefined
    ? (expectsImage || /"(blob|data)"\s*:/.test(raw) ? '' : raw)
    : JSON.stringify(envelope, (key, value) => {
      if ((key === 'blob' || key === 'data') && typeof value === 'string') {
        masked = true
        return '…'
      }
      return value
    }, 2)
  const body = redactBearer(display, token)
  const label = `${method} · ${responseStatus(response.status)}`
  if (!response.ok) return { label: `${label} · HTTP エラー`, body }
  if (!id && response.status === 202 && !raw) return { label, body, result: {} }
  if (id && isObject(envelope) && envelope.jsonrpc === '2.0' && envelope.id === id) {
    if (isObject(envelope.error) && !('result' in envelope) && typeof envelope.error.code === 'number') {
      return { label: `${label} · JSON-RPC エラー (${envelope.error.code})`, body }
    }
    if (isObject(envelope.result) && !('error' in envelope)) {
      if (method === 'tools/call' && envelope.result.isError === true) return { label: `${label} · ツール実行エラー`, body }
      const image = expectsImage ? imageBlock(envelope.result, method) : undefined
      if (expectsImage && !image) return { label: `${label} · 画像の形式エラー`, body }
      const safe = masked ? parseJson(body) : envelope
      return { label, body, image, result: isObject(safe) && isObject(safe.result) ? safe.result : undefined }
    }
  }
  return { label: `${label} · JSON-RPC 応答形式エラー`, body }
}

export async function listMcpTools(bearer: string, signal: AbortSignal) {
  const token = bearerToken(bearer)
  const init = await post('initialize', token, signal, undefined, {
    protocolVersion: versions[0], capabilities: {}, clientInfo: { name: 'sousarc-verifier', version: '0.3.0' },
  })
  if (!init.result) return { response: init }
  const version = versions.find(version => version === init.result?.protocolVersion)
  if (!version) return { response: { ...init, label: `${init.label} · 対応していない MCP プロトコル版` } }

  const { capabilities } = init.result
  const resources = isObject(capabilities) && isObject(capabilities.resources)
  const ready = await post('notifications/initialized', token, signal, version)
  if (!ready.result) return { response: ready }
  const tools = new Map<string, McpTool>()
  const cursors = new Set<string>()
  let cursor: string | undefined
  while (true) {
    const list = await post('tools/list', token, signal, version, cursor === undefined ? undefined : { cursor })
    if (!list.result) return { response: list }
    const { tools: page, nextCursor } = list.result
    const invalid = { response: { ...list, label: `${list.label} · ツール一覧の形式エラー` } }
    if (!Array.isArray(page)) return invalid
    for (const tool of page) {
      if (!isTool(tool) || tools.has(tool.name)) return invalid
      tools.set(tool.name, tool)
    }
    if (nextCursor === undefined) return { response: list, connection: { version, resources, tools: [...tools.values()] } }
    if (typeof nextCursor !== 'string' || cursors.has(nextCursor)) return invalid
    cursors.add(nextCursor)
    cursor = nextCursor
  }
}

export function requestMcpResource(bearer: string, signal: AbortSignal, version: Version, method: ResourceMethod, uri: string) {
  return post(method, bearerToken(bearer), signal, version, method === 'resources/read' ? { uri: uri.trim() } : undefined)
}

export async function callMcpTool(bearer: string, signal: AbortSignal, version: Version, tool: McpTool, source: string) {
  const token = bearerToken(bearer)
  const args = jsonObject(source, '引数に JSON オブジェクトを入力してください。')
  const response = await post('tools/call', token, signal, version, { name: tool.name, arguments: args })
  const content = toolText(response.result?.content)
  return { ...response, args, text: redactBearer(content.join('\n\n'), token) }
}

function toolText(content: unknown) {
  return Array.isArray(content)
    ? content.flatMap(item => isObject(item) && item.type === 'text' && typeof item.text === 'string' ? [item.text] : [])
    : []
}

export function mcpReadExample(tool: McpTool, session: VerifierSession, format: 'markdown' | 'annotated' | 'json_markdown' = 'markdown') {
  if (!['get_document', 'get_section', 'get_node'].includes(tool.name)) return
  const { properties } = tool.inputSchema
  if (!isObject(properties) || !isObject(properties.format) || !Array.isArray(properties.format.enum)
    || !properties.format.enum.includes(format)) return
  const current = session.code && properties.session_code
  return {
    ...(current ? { session_code: session.code } : { handle: '' }),
    ...(tool.name === 'get_node' && { node: '' }),
    ...(tool.name === 'get_section' && !current && { heading: '' }),
    format,
    ...(format === 'annotated' && { expand_collapses: false, images: 'links' }),
  }
}

export function mcpSessionExample(tool: McpTool, session: VerifierSession) {
  const { properties } = tool.inputSchema
  if (!isObject(properties) || !Object.hasOwn(properties, 'session_code')) return undefined
  const session_code = session.code
  if (tool.name === 'manage_session') return session_code ? { action: 'status', session_code } : { action: 'create' }
  if (tool.name === 'move_cursor') return { session_code, action: 'open', base_revision: session.revision ?? 0, key: '' }
  if (session_code && tool.name === 'search') return { session_code, query: '' }
  return session_code ? { session_code } : undefined
}

export function mcpSessionChange(
  tool: McpTool,
  session: VerifierSession,
  args: Record<string, unknown>,
  result: Record<string, unknown> | undefined,
  bearer: string,
): VerifierSession | undefined {
  if (!result) return undefined
  const create = tool.name === 'manage_session' && args.action === 'create'
  if (tool.name === 'manage_session' && args.action === 'close') {
    return args.session_code === session.code ? { code: '' } : undefined
  }
  if (!create && tool.name !== 'move_cursor' && !(tool.name === 'manage_session' && args.action === 'status')) return undefined
  const updated = readVerifierSession(result.structuredContent, bearer)
    ?? toolText(result.content).map(text => readVerifierSession(parseJson(text), bearer)).find(value => value !== undefined)
  return updated && (create || updated.code === args.session_code) ? updated : undefined
}
