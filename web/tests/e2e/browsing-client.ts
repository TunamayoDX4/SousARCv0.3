import { expect } from '@playwright/test'
import { readFile } from 'node:fs/promises'
import { request } from 'node:https'
import { book, test as libraryTest } from './editor-library.ts'

const external = '/api/v1/external'
const tokens = '/api/v1/auth/api-tokens'

type Reply = {
  status: number
  mediaType: string
  text: string
  body: Buffer
  contentLength?: string
  cacheControl?: string
  contentTypeOptions?: string
  mcpSessionId?: string
}

export function json<T>(reply: Reply, statuses = [200]): T {
  expect(statuses, 'HTTP ' + reply.status).toContain(reply.status)
  expect(reply.mediaType).toBe('application/json')
  try {
    return JSON.parse(reply.text) as T
  } catch {
    throw Error('Invalid JSON response')
  }
}

type ToolResult<T> = {
  structuredContent: T
  content: { type: string; text: string }[]
  isError?: boolean
}

type Permissions = { sessions?: boolean; write?: boolean; images?: boolean; bookKey?: string }

export type Pat = Awaited<ReturnType<ReturnType<typeof browsingClient>['issue']>>

function browsingClient(origin: string, ca: Buffer, cookie: string) {
  // Use the harness CA. Keep bearer headers, response bodies and the browser cookie out of Playwright call logs.
  async function send(method: string, path: string, headers: Record<string, string>, data?: object) {
    const payload = data === undefined ? undefined : Buffer.from(JSON.stringify(data))
    if (payload) {
      headers['Content-Type'] = 'application/json'
      headers['Content-Length'] = String(payload.length)
    }
    return new Promise<Reply>((resolve, reject) => {
      const req = request(new URL(path, origin), { method, headers, ca, family: 4, timeout: 15000 }, res => {
        const chunks: Buffer[] = []
        res.on('data', chunk => chunks.push(chunk))
        res.on('error', () => reject(Error('HTTPS response interrupted')))
        res.on('end', () => {
          const body = Buffer.concat(chunks)
          resolve({
            status: res.statusCode ?? 0,
            mediaType: (res.headers['content-type'] ?? '').split(';')[0],
            body,
            get text() { return body.toString('utf8') },
            contentLength: res.headers['content-length'],
            cacheControl: res.headers['cache-control'],
            contentTypeOptions: res.headers['x-content-type-options']?.toString(),
            mcpSessionId: res.headers['mcp-session-id']?.toString(),
          })
        })
      })
      req.on('error', error => reject(Error('HTTPS request failed: ' + (error as NodeJS.ErrnoException).code)))
      req.on('timeout', () => req.destroy(Error('timeout')))
      req.end(payload)
    })
  }

  const admin = () => ({ Cookie: cookie, Origin: origin, 'X-SousARC-CSRF': '1' })
  let id = 0
  return {
    async issue(name: string, { sessions, write = false, images, bookKey = book.key }: Permissions = {}) {
      const response = await send('POST', tokens, admin(), {
        name, target: { kind: 'book', key: bookKey }, read: true, write, sessions, images,
      })
      const pat = json<{ id: string; token: string; expires_at: number }>(response, [201])
      expect(Boolean(pat.id && pat.token && pat.expires_at)).toBe(true)
      const bearer = () => ({ Authorization: 'Bearer ' + pat.token })
      const mcp = (message: object, version?: string) => send('POST', '/api/v1/mcp', {
        ...bearer(), Accept: 'application/json, text/event-stream',
        ...(version ? { 'MCP-Protocol-Version': version } : {}),
      }, message)
      const rpc = (name: string, args: object, version?: string) =>
        mcp({ jsonrpc: '2.0', id: ++id, method: 'tools/call', params: { name, arguments: args } }, version)
      return {
        expiresAt: pat.expires_at,
        revoke: () => send('DELETE', tokens + '/' + encodeURIComponent(pat.id), admin()),
        rest: (method: string, path: string, data?: object) => send(method, external + path, bearer(), data),
        mcp,
        rpc,
        async tool<T>(name: string, args: object) {
          const response = json<{ result?: ToolResult<T>; error?: object }>(await rpc(name, args))
          expect(Boolean(response.error), name + ' RPC error').toBe(false)
          expect(Boolean(response.result && !response.result.isError), name + ' tool success').toBe(true)
          return response.result!
        },
      }
    },
  }
}

export const test = libraryTest.extend<{ browse: ReturnType<typeof browsingClient> }>({
  browse: async ({ page, library }, use) => {
    const cookies = await page.context().cookies(library.url)
    const cookie = cookies.map(c => c.name + '=' + c.value).join('; ')
    await page.goto('about:blank')
    await use(browsingClient(library.url, await readFile(library.publicCa), cookie))
  },
})
