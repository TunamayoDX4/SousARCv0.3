// Destructive tests are confined to a new synthetic harness root and an
// offline disposable container. Never pass requests or credentials as argv.
import { test } from 'node:test'
import { randomBytes, randomUUID } from 'node:crypto'
import { mkdir, readFile, realpath, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { chromium } from '@playwright/test'
import { childOutput } from './childProcess.ts'
import { startHarness } from './e2e/harness.ts'
import { register } from './e2e/editor-library.ts'

const repo = fileURLToPath(new URL('../../', import.meta.url))

async function fixture(logs: string, login: string, subject: string, uid: number) {
  const root = join(logs, '../../..')
  const data = await readFile(join(logs, 'authority/user_important_ops.log'), 'utf8')
  const created = data.trim().split('\n').map(line => JSON.parse(line))
    .find(row => row.operation === 'account.create' && row.outcome === 'success')
  if (!created?.actor_hash || !created.key_id || !created.timestamp)
    throw new Error('test.permissions.missing_fact')
  const at: string = created.timestamp
  const dir = join(root, 'requests')
  await mkdir(dir, { mode: 0o700 })
  const store = (name: string, bytes: string) => writeFile(join(dir, name), bytes, { mode: 0o600, flag: 'wx' })
  const operator = randomUUID()
  const now = Date.now()
  const deadline = now + 3600000
  for (const job of ['lookup', 'rotate', 'second']) {
    const keys = job === 'rotate'
    const request = {
      id: randomUUID(), operator, expires: Math.floor(deadline / 1000),
      action: keys ? { type: 'rotate', reason: 'manual' } : {
        type: 'lookup', subject, login, at, from: at, to: at,
        operations: ['account.create'], purpose: 'access_request',
      },
    }
    const grant = {
      version: 1, operator_uid: uid, operator_verified: true, allow_lookup: !keys,
      allow_keys: keys, subject_verified: !keys, consent: !keys, request,
    }
    await store(job + '-grant', JSON.stringify(grant))
    await store(job + '-request', JSON.stringify(request))
  }
  await store('fact', JSON.stringify([{ timestamp: at, operation: 'account.create', outcome: 'success', code: null }]))
  const plain = [login, subject, subject.replaceAll('-', ''), operator, 'private-' + login]
  await store('plain', plain.join('\n') + '\n')
  await store('private', [...plain, created.actor_hash].join('\n') + '\n')
  const expires = new Date(deadline).toISOString()
  for (const service of ['authority', 'content']) {
    const files = ['application.log', 'user_important_ops.log', 'user_security_ops.log', 'db.log',
      'error.log', service === 'authority' ? 'conn_content.log' : 'conn_authority.log']
    await store(service + '-view', JSON.stringify({
      version: 1, revision: 1, audit: true, expires, start: new Date(now - 3600000).toISOString(),
      end: expires, inputs: [{ service, files }], fields: 'all',
    }))
  }
  return root
}

async function checkAccess(root: string, logs: string) {
  const tui = await realpath(process.env.SOUSARC_TEST_LOG_TUI ?? join(repo, 'target/debug/sousarc-logs'))
  if ([root, logs, tui].some(path => /[,"\r\n]/.test(path))) throw new Error('test.permissions.mount')
  // The catalog checks device/inode. Only the fresh log directory has to
  // remain writable at the original filesystem location.
  const result = childOutput('fixture', 'docker', [
    'run', '--rm', '--network', 'none', '--pull', 'never', '-i',
    '--mount', 'type=bind,source=' + root + ',target=/fixture,readonly',
    '--mount', 'type=bind,source=' + logs + ',target=/srv/qa/var/log/sousarc',
    '--mount', 'type=bind,source=' + tui + ',target=/usr/local/bin/sousarc-logs,readonly',
    '--entrypoint', '/usr/bin/timeout', 'postgres:18-trixie', '90s', '/bin/bash', '-s',
  ], { input: await readFile(new URL('./logging.permissions.sh', import.meta.url)) })
  if (result !== 'logging permissions passed\n') throw new Error('test.permissions.result')
}

test('isolated audit administration and read-only TUI', async () => {
  const uid = process.getuid?.()
  if (process.platform !== 'linux' || !uid) throw new Error('test.permissions.linux_user_required')
  const h = await startHarness('fjall', { emailDelivery: false, logInspection: 'trace' })
  try {
    const browser = await chromium.launch()
    try {
      const page = await browser.newPage({ ignoreHTTPSErrors: true })
      const login = 'private' + randomBytes(7).toString('hex')
      await register(page, h.base + '/', login)
      const subject = await page.evaluate(async ({ base, login }) => {
        const me = await fetch(base + '/api/v1/auth/me')
        const profile = await fetch(base + '/api/v1/auth/profile', {
          headers: { 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
          method: 'POST', body: JSON.stringify({ display_name: 'private-' + login }),
        })
        return me.ok && profile.ok ? (await me.json()).key : null
      }, { base: h.base, login })
      if (typeof subject !== 'string' || !/^[0-9a-f-]{36}$/.test(subject))
        throw new Error('test.permissions.account')
      const logs = await h.stopForLogInspection()
      await checkAccess(await fixture(logs, login, subject, uid), logs)
    } finally { await browser.close() }
  } catch { throw new Error('test.permissions.failed') }
  finally { await h.close().catch(() => { throw new Error('test.permissions.cleanup') }) }
})
