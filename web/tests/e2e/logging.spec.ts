import { test, type Page } from '@playwright/test'
import { randomBytes } from 'node:crypto'
import { lstat, readFile, readdir } from 'node:fs/promises'
import { join } from 'node:path'
import { register } from './editor-library.ts'
import { startHarness } from './harness.ts'

type Service = 'authority' | 'content'
type Row = Record<string, unknown>

// Never pass a log line, response, credential or path to a test reporter.
function check(ok: unknown, reason: string): asserts ok {
  if (!ok) throw new Error('test.logging.' + reason)
}

const header = ['schema_version', 'timestamp', 'level', 'service', 'category', 'event',
  'projection', 'log_event_id', 'trace_id', 'span_id']
const summary = new Set([...header, 'parent_span_id', 'outcome', 'code'])
const allowed = new Set([...summary, 'connection_id', 'refs', 'operation', 'stage', 'method',
  'route', 'status', 'driver', 'duration_ms', 'count', 'attempt', 'actor_hash', 'key_id',
  'previous_key_id', 'next_key_id', 'reason'])

function parse(line: string): Row {
  try {
    const row = JSON.parse(line) as Row
    if (header.every(key => key in row) && Object.keys(row).every(key => allowed.has(key))) return row
  } catch { /* no input text in the diagnostic */ }
  throw new Error('test.logging.schema')
}

async function readRole(base: string, service: Service, secrets: string[], dbInfo = true) {
  const root = join(base, service)
  const expected = ['application.log', 'db.log', 'user_important_ops.log', 'user_security_ops.log',
    service === 'authority' ? 'conn_content.log' : 'conn_authority.log', 'error.log']
  const files = await readdir(root)
  check(files.length === 6 && expected.every(file => files.includes(file)), 'files')
  const full = new Map<unknown, Row>()
  const copies = new Set<unknown>()
  for (const file of expected) {
    const path = join(root, file)
    const meta = await lstat(path)
    check(meta.isFile() && meta.nlink === 1 && (meta.mode & 0o7777) === 0o600, 'mode')
    const data = await readFile(path, 'utf8')
    check(!data.includes('\r') && (!data || data.endsWith('\n')), 'framing')
    check(!secrets.some(secret => data.includes(secret)), 'private_value')
    const lines = data.split('\n').slice(0, -1)
    if (file !== 'error.log' && (file !== 'db.log' || dbInfo)) check(lines.length > 0, 'missing_category')
    for (const line of lines) {
      check(Buffer.byteLength(line) < 16384, 'oversize')
      const row = parse(line)
      check(row.service === service && row.schema_version === 1, 'service')
      check(!secrets.some(secret => JSON.stringify(row).includes(secret)), 'decoded_value')
      if (file === 'error.log') {
        const original = full.get(row.log_event_id)
        check(original && row.level === 'ERROR' && row.projection === 'error', 'orphan')
        for (const [key, value] of Object.entries(row)) {
          check(summary.has(key) && (key === 'projection' || original[key] === value), 'projection')
        }
        copies.add(row.log_event_id)
      } else {
        check(row.projection === 'full' && row.category + '.log' === file, 'route')
        if (service === 'content') check(!('actor_hash' in row || 'key_id' in row), 'content_actor')
        const previous = full.get(row.log_event_id)
        check(!previous || JSON.stringify(row) === JSON.stringify(previous), 'collision')
        full.set(row.log_event_id, row)
      }
    }
  }
  const rows = [...full.values()]
  for (const row of rows) {
    const audit = row.category === 'user_important_ops' || row.category === 'user_security_ops'
    check(copies.has(row.log_event_id) === (row.level === 'ERROR' && (service === 'authority' || !audit)), 'summary')
  }
  const lifecycle = ['service.start', 'service.stop', 'connection.tls']
  if (dbInfo) lifecycle.push('db.open', 'db.close')
  for (const event of lifecycle) {
    check(rows.some(row => row.event === event && row.outcome === 'success'), 'missing.' + event)
  }
  return rows
}

async function exercise(page: Page, base: string, id: string, trace: string, parent: string) {
  try {
    return await page.evaluate(async ({ base, id, trace, parent }) => {
      const request = (path: string, data?: object) => fetch(base + '/api/v1/auth/' + path, {
        headers: {
          'Content-Type': 'application/json', 'X-SousARC-CSRF': '1', 'X-Request-ID': trace,
          'X-SousARC-Trace-ID': trace, 'X-SousARC-Parent-Span-ID': parent,
          traceparent: '00-' + trace + '-' + parent + '-01', baggage: id,
        },
        method: data ? 'POST' : 'GET', body: data ? JSON.stringify(data) : undefined,
      })
      const me = await request('me')
      const { key } = await me.json()
      const profile = await request('profile', { display_name: 'private-' + id })
      const receipts = await Promise.all(Array.from({ length: 8 }, async () => {
        const res = await request('me')
        await res.arrayBuffer()
        return res.ok ? res.headers.get('x-request-id') : null
      }))
      const logout = await request('logout', {})
      const signedOut = await request('me')
      await signedOut.arrayBuffer()
      const recoveries = []
      for (const user of [id, 'missing-' + id]) {
        const recovery = await request('recovery/start', { id: user, method: 'code' })
        recoveries.push(recovery.ok && !recovery.headers.has('x-request-id'))
      }
      return {
        key, receipts, recoveries, ok: me.ok && profile.ok && logout.ok && signedOut.status === 401,
        signedOut: signedOut.headers.get('x-request-id'),
        trace: profile.headers.get('x-request-id'),
        internal: profile.headers.has('x-sousarc-trace-id') || profile.headers.has('x-sousarc-parent-span-id'),
      }
    }, { base, id, trace, parent })
  } catch { throw new Error('test.logging.request') }
}

for (const logInspection of ['defaults', 'trace', 'mixed'] as const) {
  test('監査事実と通常の読取り、復旧の秘匿を照合する ' + logInspection, async ({ page }, info) => {
    const harness = await startHarness(info.project.name as Parameters<typeof startHarness>[0],
      { publicPath: '/nested/', emailDelivery: false, logInspection })
    try {
      const id = 'private' + randomBytes(7).toString('hex')
      const foreign = randomBytes(16).toString('hex')
      const parent = randomBytes(8).toString('hex')
      await register(page, harness.base + '/', id)
      const cookies = (await page.context().cookies()).map(c => c.value)
      const result = await exercise(page, harness.base, id, foreign, parent)
      check(result.ok && cookies.length && typeof result.key === 'string', 'operation')
      check(!result.internal && result.recoveries.every(Boolean), 'headers')
      const traces = [result.trace, result.signedOut, ...result.receipts]
      check(traces.every(v => v && v !== foreign && /^[a-f0-9]{32}$/.test(v)) && new Set(traces).size === traces.length, 'receipts')
      const logs = await harness.stopForLogInspection()
      const secrets = [id, foreign, parent, ...cookies, result.key, result.key.replaceAll('-', '')]
      const authority = await readRole(logs, 'authority', secrets)
      const content = await readRole(logs, 'content', secrets, logInspection !== 'mixed')
      const authReads = authority.filter(r =>
        r.operation === 'auth.options' || r.operation === 'auth.me' || r.operation === 'oauth.discovery')
      check(authReads.every(r => r.event === 'resource.operation'), 'read.kind')
      const afterLogout = authority.filter(r => r.trace_id === result.signedOut)
      check(afterLogout.filter(r => r.event === 'http.response' && r.status === 401).length === 1, 'read.signed_out')
      const publicProbe = content.filter(r => r.trace_id === result.signedOut)
      check(publicProbe.filter(r => r.event === 'http.response' && r.status === 401).length === 1, 'read.public_status')
      check(!publicProbe.some(r => r.event === 'security.operation'), 'read.public_audit')
      if (logInspection === 'defaults') {
        check(!authReads.some(r => r.outcome === 'success' || r.code === 'AUTH_DENIED'), 'read.noise')
        for (const rows of [authority, content]) {
          check(rows.every(r => r.level !== 'DEBUG' && r.level !== 'TRACE'), 'default.level')
          // A slow database or a genuinely new TLS connection may still be observable.
          const reads = rows.filter(r => result.receipts.some(id => r.trace_id === id))
          check(!reads.some(r => r.level === 'INFO' && r.event !== 'connection.tls'), 'default.noise')
        }
      } else {
        check(authority.some(r => r.event === 'connection.tls' && r.level === 'TRACE'), 'connection.trace')
        check(content.some(r => r.event === 'http.body' && r.level === 'TRACE'), 'application.trace')
        if (logInspection === 'mixed') {
          check(!authority.some(r => r.category === 'application' && r.level === 'TRACE'), 'application.debug_limit')
          check(!authority.some(r => r.category === 'db' && (r.level === 'TRACE' || r.level === 'DEBUG')), 'db.info_limit')
          check(content.every(r => r.category !== 'db' || r.level === 'WARN' || r.level === 'ERROR'), 'db.warn_limit')
          check(!content.some(r => r.category === 'conn_authority' && r.level === 'TRACE'), 'connection.debug_limit')
        } else {
          check(authority.some(r => r.event === 'db.operation' && r.level === 'DEBUG'), 'db.debug')
          check(content.some(r => r.event === 'upstream.body' && r.level === 'TRACE'), 'connection.body_trace')
        }
        const denied = afterLogout.filter(r => r.operation === 'auth.me')
        check(denied.length === 1 && denied[0].level === 'DEBUG' && denied[0].code === 'AUTH_DENIED', 'read.detail')
        for (const id of result.receipts) {
          const checks = authReads.filter(r => r.trace_id === id && r.operation === 'auth.me')
          check(checks.length === 1 && checks[0].level === 'DEBUG' && checks[0].outcome === 'success', 'read.success')
        }
        for (const trace of traces) {
          const local = content.filter(r => r.trace_id === trace)
          const remote = authority.filter(r => r.trace_id === trace)
          const send = local.filter(r => r.event === 'upstream.request')
          const inbound = remote.filter(r => r.event === 'http.response')
          check(send.length === 1 && send[0].level === 'DEBUG' && inbound.length === 1 && inbound[0].parent_span_id === send[0].span_id, 'span')
          check(local.some(r => r.event === 'http.response' && r.span_id === send[0].parent_span_id), 'parent')
        }
      }
      const account = authority.filter(r => r.operation === 'account.create' && r.outcome === 'success')
      const profile = authority.filter(r => r.trace_id === result.trace && r.operation === 'account.profile')
      check(account.length === 1 && profile.length === 1 && profile[0].outcome === 'success', 'facts')
      check(typeof account[0].actor_hash === 'string' && /^[0-9a-f]{64}$/.test(account[0].actor_hash)
        && profile[0].actor_hash === account[0].actor_hash && !!profile[0].key_id, 'pseudonym')
      check(content.some(r => r.trace_id === result.trace && r.operation === 'account.profile' && r.outcome === 'unknown'), 'relay')
      const recovery = [...authority, ...content].filter(r => r.operation === 'recovery.start')
      check(recovery.length === 4 && new Set(recovery.map(r => r.trace_id)).size === 4, 'recovery.count')
      for (const row of recovery) {
        check(row.event === 'security.operation' && row.stage === 'start' && row.outcome === 'unknown'
          && Object.keys(row).length === header.length + 3, 'recovery.shape')
        check([...authority, ...content].filter(r => r.trace_id === row.trace_id).length === 1, 'recovery.link')
      }
    } finally {
      await harness.close()
    }
  })
}
