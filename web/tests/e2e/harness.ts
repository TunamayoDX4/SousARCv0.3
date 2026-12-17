import { spawn, execFileSync, type ChildProcess } from 'node:child_process'
import { once } from 'node:events'
import {
  mkdtemp,
  mkdir,
  writeFile,
  readFile,
  readdir,
  rm,
} from 'node:fs/promises'
import { createConnection, createServer, isIPv4 } from 'node:net'
import https from 'node:https'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { randomUUID } from 'node:crypto'
import { setTimeout as delay } from 'node:timers/promises'

const repo = fileURLToPath(new URL('../../../', import.meta.url))
const bin = process.env.SOUSARC_BIN_DIR ?? resolve(repo, 'target/debug')
const suffix = process.platform === 'win32' ? '.exe' : ''
const authorityBin = join(bin, 'sousarc-authority' + suffix)
const contentBin = join(bin, 'sousarc-content' + suffix)
type Backend = 'fjall' | 'postgresql'
type HarnessOptions = {
  emailDelivery?: boolean
  imageStorage?: 'local' | 's3'
  maxRelationHops?: number
  verifierProtocols?: readonly ('http' | 'mcp')[]
}

function imageStorageConfig(storage: HarnessOptions['imageStorage']): string {
  if (storage === undefined) return ''
  const images = `[images]
active_storage="${storage}"
default_user_quota_bytes=268435456
max_upload_bytes=33554432
`
  if (storage === 'local') return images + `[images.storages.local]
kind="filesystem"
root="resources/images"
`

  const endpoint = process.env.SOUSARC_TEST_S3_ENDPOINT
  if (!endpoint) throw Error('SOUSARC_TEST_S3_ENDPOINT にテスト用 S3 の URL を指定してください')
  const url = URL.parse(endpoint)
  const hostname = url?.hostname ?? ''
  const loopback = hostname === 'localhost' || hostname === '[::1]'
    || (isIPv4(hostname) && hostname.startsWith('127.'))
  if (!url || url.protocol !== 'http:' || !loopback || url.username || url.password || /[?#]/.test(url.href))
    throw Error('SOUSARC_TEST_S3_ENDPOINT には認証情報・クエリー・フラグメントのない HTTP ループバック URL を指定してください')
  return images + `[images.storages.s3]
kind="s3"
endpoint=${JSON.stringify(url.href)}
region="us-east-1"
bucket="sousarc-test"
prefix="e2e/${randomUUID()}"
access_key_env="AWS_ACCESS_KEY_ID"
secret_key_env="AWS_SECRET_ACCESS_KEY"
`
}

function editorTagBinary(outputDir: string): string {
  const name = 'editor-e2e-tags'
  const output = execFileSync('cargo', [
    'build', '--locked', '-p', 'sousarc-documents', '--example', name,
    '--target-dir', outputDir, '--message-format=json-render-diagnostics',
  ], { cwd: repo, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 16 * 1024 * 1024 })
  // Cargo が生成した実行ファイルは権威・配信サーバーの SOUSARC_BIN_DIR と別に置ける。
  for (const line of output.trimEnd().split('\n')) {
    const message = JSON.parse(line)
    const executable: unknown = message.executable
    if (message.reason === 'compiler-artifact' && message.target.name === name
        && message.target.kind.includes('example') && typeof executable === 'string') {
      return executable
    }
  }
  throw new Error('テスト用タグの実行ファイルを特定できませんでした。')
}

async function availablePort() {
  const s = createServer()
  s.listen(0, '127.0.0.1')
  await once(s, 'listening')
  const address = s.address()
  if (!address || typeof address === 'string')
    throw Error('port allocation failed')
  await new Promise<void>((r) => s.close(() => r()))
  return address.port
}
export async function startHarness(
  backend: Backend,
  { emailDelivery = true, imageStorage, maxRelationHops, verifierProtocols }: HarnessOptions = {},
) {
  const images = imageStorageConfig(imageStorage)
  const dir = await mkdtemp(join(tmpdir(), 'sousarc-e2e-'))
  const file = join(dir, 'config.toml')
  const maildir = join(dir, 'mail')
  const certs = join(dir, 'certs')
  const schema = 'qa_' + randomUUID().replaceAll('-', '')
  const env = { ...process.env }
  const children = new Set<ChildProcess>()
  let messages = ''
  let pgEnv: NodeJS.ProcessEnv | undefined
  function sql(statement: string) {
    execFileSync('psql', ['-X', '-w', '-v', 'ON_ERROR_STOP=1', '-q'], {
      env: pgEnv,
      input: statement,
      stdio: ['pipe', 'ignore', 'pipe'],
    })
  }
  function run(command: string, args: string[]) {
    const p = spawn(command, args, { env, stdio: ['ignore', 'ignore', 'pipe'] })
    p.stderr?.on('data', (chunk) => {
      messages = (messages + chunk).slice(-3000)
    })
    children.add(p)
    p.once('error', (error) => {
      messages += ' ' + error.message
    })
    p.once('exit', () => children.delete(p))
    return p
  }
  async function stop(p: ChildProcess) {
    if (p.exitCode !== null || p.signalCode !== null || !p.pid) return
    const exited = once(p, 'exit')
    p.kill('SIGTERM')
    const timer = setTimeout(() => p.kill('SIGKILL'), 3000)
    try {
      await exited
    } finally {
      clearTimeout(timer)
    }
  }
  async function close() {
    await Promise.all([...children].map(stop))
    if (pgEnv) sql('DROP SCHEMA "' + schema + '" CASCADE;')
    await rm(dir, { recursive: true, force: true })
  }
  try {
    if (backend === 'postgresql') {
      if (!env.SOUSARC_TEST_DATABASE_URL)
        throw Error(
          'SOUSARC_TEST_DATABASE_URL にテストDBのURLを指定してください',
        )
      const u = new URL(env.SOUSARC_TEST_DATABASE_URL)
      const dbEnv = {
        ...env,
        PGHOST: u.hostname,
        PGPORT: u.port || '5432',
        PGUSER: decodeURIComponent(u.username),
        PGPASSWORD: decodeURIComponent(u.password),
        PGDATABASE: decodeURIComponent(u.pathname.slice(1)),
      }
      execFileSync('psql', ['-X', '-w', '-v', 'ON_ERROR_STOP=1', '-q'], {
        env: dbEnv,
        input: 'CREATE SCHEMA "' + schema + '";',
      })
      pgEnv = dbEnv
      u.searchParams.set('options', '-c search_path=' + schema)
      env.SOUSARC_QA_URL = u.toString()
    }
    await mkdir(maildir)
    execFileSync('cargo', ['xtask', 'dev-certs', certs], {
      cwd: repo,
      stdio: 'pipe',
    })
    const ports = new Set<number>()
    while (ports.size < 2) ports.add(await availablePort())
    const [authorityPort, webPort] = [...ports]
    const url = 'https://localhost:' + webPort
    const authority = 'https://localhost:' + authorityPort
    const body = `[authority]
listen="127.0.0.1:${authorityPort}"
cert="certs/authority.pem"
key="certs/authority.key"
client_ca="certs/client-ca.pem"
${maxRelationHops === undefined ? '' : 'max_relation_hops=' + maxRelationHops}
${env.SOUSARC_TEST_SEARCH_DICTIONARY ? 'search_dictionary=' + JSON.stringify(env.SOUSARC_TEST_SEARCH_DICTIONARY) : ''}
[content]
listen="127.0.0.1:${webPort}"
cert="certs/web.pem"
key="certs/web.key"
authority_url="${authority}"
authority_ca="certs/authority-ca.pem"
client_cert="certs/client.pem"
client_key="certs/client.key"
ui_dir=${JSON.stringify(join(repo, 'web/dist'))}
${env.SOUSARC_TEST_CONTENT_DICTIONARY ? 'search_dictionary=' + JSON.stringify(env.SOUSARC_TEST_CONTENT_DICTIONARY) : ''}
[storage]
driver="${backend}"
path="data"
url_env="SOUSARC_QA_URL"
${images}[auth]
public_origin="${url}"
rp_id="localhost"
${verifierProtocols === undefined ? '' : 'api_verifier.enabled=' + JSON.stringify(verifierProtocols)}
`
    let smtp: ChildProcess | undefined
    async function configureEmail(enabled: boolean) {
      if (smtp) {
        await stop(smtp)
        smtp = undefined
      }
      if (!enabled) {
        await writeFile(file, body)
        return
      }

      let smtpPort = await availablePort()
      while (ports.has(smtpPort)) smtpPort = await availablePort()
      await writeFile(file, body + `email_delivery_enabled=true
smtp_host="127.0.0.1"
smtp_port=${smtpPort}
smtp_tls=false
mail_from="sousarc@localhost.test"
`)
      smtp = run('python3', [
        join(repo, 'scripts/test-smtp.py'),
        '--port', String(smtpPort),
        '--out', maildir,
      ])
      for (let i = 0; i < 80 && smtp.exitCode === null; i++) {
        const listening = await new Promise<boolean>((resolve) => {
          const socket = createConnection({ host: '127.0.0.1', port: smtpPort })
          socket.once('data', () => {
            socket.end()
            resolve(true)
          })
          socket.once('error', () => resolve(false))
          socket.setTimeout(250, () => {
            socket.destroy()
            resolve(false)
          })
        })
        if (listening) return
        await delay(25)
      }
      throw Error('SMTP の起動確認に失敗 ' + messages)
    }
    await configureEmail(emailDelivery)
    const startAuthority = () =>
      run(authorityBin, ['serve', '--config', file])
    let auth = startAuthority()
    const startContent = () => run(contentBin, ['--config', file])
    let content = startContent()
    const webCa = await readFile(join(certs, 'public-ca.pem'))
    const ca = await readFile(join(certs, 'authority-ca.pem'))
    async function status(target: string, trusted: Buffer, options: https.RequestOptions = {}) {
      return new Promise<number>((ok, fail) => {
        const req = https.get(
          target,
          { ca: trusted, family: 4, timeout: 1000, ...options },
          (res) => {
            res.resume()
            ok(res.statusCode ?? 0)
          },
        )
        req.on('error', fail)
        req.on('timeout', () => req.destroy(Error('timeout')))
      })
    }
    async function ready() {
      for (let i = 0; i < 160; i++) {
        if (auth.exitCode !== null || content.exitCode !== null) break
        if (
          (await status(url + '/api/v1/auth/me', webCa).catch(() => 0)) === 401
        )
          return
        await delay(125)
      }
      throw Error('起動確認に失敗 ' + messages)
    }
    await ready()
    const authUrl = authority + '/api/v1/auth/me'
    const identity = {
      cert: await readFile(join(certs, 'client.pem')),
      key: await readFile(join(certs, 'client.key')),
    }
    if ((await status(authUrl, ca, identity)) !== 401)
      throw Error('正規のクライアント証明書で権威に接続できません')
    const wrongIdentity = {
      cert: await readFile(join(certs, 'web.pem')),
      key: await readFile(join(certs, 'web.key')),
    }
    const invalidConnections = [
      status(authUrl, ca),
      status(authUrl, webCa, identity),
      status(authUrl, ca, wrongIdentity),
      status(authUrl, ca, { ...identity, maxVersion: 'TLSv1.2' }),
    ]
    if ((await Promise.allSettled(invalidConnections)).some(r => r.status === 'fulfilled'))
      throw Error('TLSバージョン・CA・クライアント証明書の検証に失敗しました')
    async function restart(whileOffline?: () => Promise<void>) {
      await stop(auth)
      try {
        await whileOffline?.()
      } finally {
        auth = startAuthority()
        await ready()
      }
    }
    async function updateDocuments(command: 'seed-sprites' | 'reindex', user: string) {
      if (backend === 'fjall') await stop(auth)
      try {
        execFileSync(
          authorityBin,
          [command, '--owner', user, '--config', file],
          { env, stdio: 'pipe' },
        )
      } finally {
        if (backend === 'fjall') {
          auth = startAuthority()
          await ready()
        }
      }
    }
    async function seedEditorTags(ownerKey: string, workshopKey: string, bookKey: string, mode?: 'tree-order') {
      // 依存の中間生成物はワークスペースで共有し、実行するバイナリはこの試験だけが配置する。
      const fixture = editorTagBinary(join(dir, 'cargo'))
      await restart(async () => {
        const args = [backend, ownerKey, workshopKey, bookKey]
        if (mode) args.push('--tree-order')
        execFileSync(fixture, args, {
          cwd: dir, env, stdio: ['ignore', 'ignore', 'inherit'],
        })
      })
    }
    return {
      url,
      publicCa: join(certs, 'public-ca.pem'),
      maildir,
      seed: (user: string) => updateDocuments('seed-sprites', user),
      seedEditorTags,
      reindex: (user: string) => updateDocuments('reindex', user),
      restart,
      restartContent: async () => {
        await stop(content)
        content = startContent()
        await ready()
      },
      setEmailDelivery: (enabled: boolean) => restart(() => configureEmail(enabled)),
      close,
      mailFiles: () => readdir(maildir),
    }
  } catch (error) {
    await close()
    throw error
  }
}
