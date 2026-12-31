import { spawn, type ChildProcess } from 'node:child_process'
import { childOutput } from '../childProcess.ts'
import { once } from 'node:events'
import {
  constants,
  copyFile,
  cp,
  lstat,
  mkdtemp,
  mkdir,
  writeFile,
  readFile,
  readdir,
  realpath,
  rm,
  stat,
} from 'node:fs/promises'
import { createConnection, createServer, isIPv4 } from 'node:net'
import https from 'node:https'
import { basename, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { randomUUID } from 'node:crypto'
import { setTimeout as delay } from 'node:timers/promises'

const repo = fileURLToPath(new URL('../../../', import.meta.url))
const suffix = process.platform === 'win32' ? '.exe' : ''
const roles = ['authority', 'content'] as const
type Role = typeof roles[number]
const share = 'usr/share/sousarc'
const binary = (role: Role) => 'usr/bin/sousarc-' + role + '-server' + suffix
const configDir = (role: Role) => 'etc/sousarc/' + role
const dataDir = (role: Role) => 'var/lib/sousarc/' + role
type Backend = 'fjall' | 'postgresql'
type HarnessOptions = {
  // As entered in content.public_url. Undefined omits both keys.
  publicPath?: string
  // A loopback HTTPS proxy may already own the browser-facing port.
  publicPort?: number
  emailDelivery?: boolean
  imageStorage?: 'local' | 's3'
  batchExport?: boolean
  maxRelationHops?: number
  verifierProtocols?: readonly ('http' | 'mcp')[]
  // Capture only the presence of process output. Never return its contents.
  logInspection?: 'defaults' | 'trace' | 'mixed'
}

// Copy only the signed deployment artifacts and their public trust chain.
// Reflinks save disk space on CoW filesystems and still have independent inodes.
export async function prepareHarnessRoot(
  source: string,
  root: string,
  dictionaries: Partial<Record<Role, string>> = {},
) {
  const frontend = share + '/frontend'
  const artifacts = [
    ...roles.flatMap(role => [
      binary(role),
      share + '/info/build-info-' + role + '.json',
      share + '/info/manifest-' + role + '.json',
      share + '/info/manifest-' + role + '.json.sig',
    ]),
    share + '/info/build-info-web.json',
    frontend,
    share + '/keys/public/signature.pem',
    share + '/keys/authority/public/as_product.pem',
    share + '/keys/authority/public/as_product.pem.sig',
    share + '/keys/content/public/cs_product.pem',
    share + '/keys/content/public/cs_product.pem.sig',
  ]
  for (const artifact of artifacts) {
    const from = resolve(source, artifact)
    // Check ancestors as well as the entries walked by cp.
    if (await realpath(from) !== from)
      throw Error('配備物にはシンボリックリンクを使用できません。')
    await cp(from, join(root, artifact), {
      recursive: artifact === frontend,
      force: false,
      errorOnExist: true,
      mode: constants.COPYFILE_FICLONE,
      filter: async (path) => {
        const meta = await lstat(path)
        if (!meta.isDirectory() && !(meta.isFile() && meta.nlink === 1))
          throw Error('配備物にはリンクや特殊ファイルを使用できません。')
        return true
      },
    })
  }
  for (const role of roles) {
    await mkdir(join(root, configDir(role), 'tls'), { recursive: true, mode: 0o750 })
    for (const dir of [
      dataDir(role) + '/db',
      dataDir(role) + '/log-state/maintenance',
      dataDir(role) + '/connect-keys/private',
      dataDir(role) + '/connect-keys/public',
      'var/log/sousarc/' + role,
      'var/cache/sousarc/' + role,
    ]) {
      await mkdir(join(root, dir), { recursive: true, mode: 0o700 })
    }
  }
  await mkdir(join(root, dataDir('authority'), 'images'), { mode: 0o700 })
  await mkdir(join(root, dataDir('authority'), 'log-keys'), { mode: 0o700 })
  await mkdir(join(root, dataDir('authority'), 'log-admin/used'), { recursive: true, mode: 0o700 })
  await mkdir(join(root, share, 'dictionaries'))
  return {
    authorityDictionary: await dictionarySetting(root, 'authority', dictionaries.authority),
    contentDictionary: await dictionarySetting(root, 'content', dictionaries.content),
  }
}

async function dictionarySetting(root: string, role: Role, path?: string): Promise<string> {
  if (!path) return ''
  if (!(await stat(join(path, 'metadata.json'))).isFile())
    throw Error('テスト用辞書の metadata.json が通常ファイルではありません。')
  const name = role + '-' + basename(resolve(path))
  await cp(path, join(root, share, 'dictionaries', name), {
    recursive: true,
    dereference: true,
    mode: constants.COPYFILE_FICLONE,
  })
  return 'search_dictionary=' + JSON.stringify(name)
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

function editorTagBinary(): string {
  const name = 'editor-e2e-tags'
  const output = childOutput('build', 'cargo', [
    'build', '--locked', '-p', 'sousarc-documents', '--example', name,
    '--message-format=json-render-diagnostics',
  ], { cwd: repo, maxBuffer: 16 * 1024 * 1024 })
  // Cargo が生成した実行ファイルは署名済みの配備物と別に置く。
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
// The OS can reuse a port between availablePort() and the server's bind.
// Only retry the initial HTTPS bind diagnostic from crates/startup. Each
// failed launch has already closed its processes, schema and temporary root.
class ListenConflict extends Error {
  constructor() { super('test.startup.port_in_use') }
}

// Match only a fixed in-use code or the legacy cause during a rolling upgrade.
const inUse = /^原因　別のプロセスがアドレスまたはポートを使用中です(?:（OS エラー \d+）)?\r?$/
const busyListener = /^SousARC STARTUP_ADDR_IN_USE service=(?:authority|content)\r?$/

export function startupFailure(line: string) {
  return busyListener.test(line) || inUse.test(line) ? new ListenConflict() : undefined
}

export async function retryListenConflict<T>(launch: () => Promise<T>) {
  for (let attempt = 1; ; attempt++) {
    try {
      return await launch()
    } catch (error) {
      if (attempt === 3 || !(error instanceof ListenConflict)) throw error
    }
  }
}

export function startHarness(backend: Backend, options: HarnessOptions = {}) {
  return retryListenConflict(() => launchHarness(backend, options))
}

async function launchHarness(
  backend: Backend,
  { publicPath, publicPort, emailDelivery = true, imageStorage, maxRelationHops, verifierProtocols, batchExport, logInspection }: HarnessOptions,
) {
  const images = imageStorageConfig(imageStorage)
  // Use the worktree filesystem so the default deployment permits reflinks.
  const scratch = join(repo, '.sousarc')
  await mkdir(scratch, { recursive: true })
  const dir = await mkdtemp(join(await realpath(scratch), 'e2e-'))
  const authorityBin = join(dir, binary('authority'))
  const contentBin = join(dir, binary('content'))
  const authorityFile = join(dir, configDir('authority'), 'authority-server.toml')
  const contentFile = join(dir, configDir('content'), 'content-server.toml')
  const maildir = join(dir, 'mail')
  const certs = join(dir, 'certs')
  const schema = 'qa_' + randomUUID().replaceAll('-', '')
  const env: NodeJS.ProcessEnv = { PATH: process.env.PATH, SystemRoot: process.env.SystemRoot }
  if (imageStorage === 's3') {
    env.AWS_ACCESS_KEY_ID = process.env.AWS_ACCESS_KEY_ID
    env.AWS_SECRET_ACCESS_KEY = process.env.AWS_SECRET_ACCESS_KEY
  }
  const children = new Set<ChildProcess>()
  let unexpectedOutput = false
  const startupErrors = new WeakMap<ChildProcess, Error>()
  let pgEnv: NodeJS.ProcessEnv | undefined
  function sql(statement: string) {
    childOutput('database', 'psql', ['-X', '-w', '-v', 'ON_ERROR_STOP=1', '-q'], { env: pgEnv, input: statement })
  }
  function run(command: string, args: string[]) {
    const server = command === authorityBin || command === contentBin
    const inspect = Boolean(logInspection && server)
    const childEnv = command === authorityBin ? env : {
      PATH: process.env.PATH, SystemRoot: process.env.SystemRoot,
    }
    const p = spawn(command, args, {
      env: inspect ? { ...childEnv, RUST_LOG: 'trace', RUST_BACKTRACE: 'full', RUST_LIB_BACKTRACE: '1' } : childEnv,
      stdio: ['ignore', inspect ? 'pipe' : 'ignore', 'pipe'],
    })
    p.stdout?.on('data', () => { unexpectedOutput = true })
    let pending = ''
    p.stderr?.setEncoding('utf8').on('data', (chunk: string) => {
      if (inspect) unexpectedOutput = true
      const lines = (pending + chunk).split('\n')
      pending = lines.pop()!
      if (pending.length > 1024) pending = 'invalid'
      for (const line of lines) {
        const failure = startupFailure(line)
        if (failure) startupErrors.set(p, failure)
      }
    })
    children.add(p)
    p.once('error', () => {
      startupErrors.set(p, new Error('test.startup.spawn_failure'))
    })
    p.stderr?.on('end', () => {
      const failure = startupFailure(pending)
      if (failure) startupErrors.set(p, failure)
    })
    p.once('close', () => children.delete(p))
    return p
  }
  async function stop(p: ChildProcess) {
    if (p.exitCode !== null || p.signalCode !== null || !p.pid) return
    const exited = once(p, 'close')
    p.kill('SIGTERM')
    const timer = setTimeout(() => p.kill('SIGKILL'), logInspection ? 35_000 : 3000)
    try {
      await exited
    } finally {
      clearTimeout(timer)
    }
  }
  async function close() {
    await Promise.all([...children].map(stop))
    try {
      if (pgEnv) sql('DROP SCHEMA "' + schema + '" CASCADE;')
    } finally {
      await rm(dir, { recursive: true, force: true })
    }
  }
  try {
    const { authorityDictionary, contentDictionary } = await prepareHarnessRoot(
      process.env.SOUSARC_ROOT_DIR ?? join(repo, '.sousarc/dev'),
      dir,
      { authority: process.env.SOUSARC_TEST_SEARCH_DICTIONARY, content: process.env.SOUSARC_TEST_CONTENT_DICTIONARY },
    )
    if (backend === 'postgresql') {
      if (!process.env.SOUSARC_TEST_DATABASE_URL)
        throw Error(
          'SOUSARC_TEST_DATABASE_URL にテストDBのURLを指定してください',
        )
      const u = new URL(process.env.SOUSARC_TEST_DATABASE_URL)
      const dbEnv = {
        PATH: process.env.PATH, SystemRoot: process.env.SystemRoot,
        PGHOST: u.hostname,
        PGPORT: u.port || '5432',
        PGUSER: decodeURIComponent(u.username),
        PGPASSWORD: decodeURIComponent(u.password),
        PGDATABASE: decodeURIComponent(u.pathname.slice(1)),
      }
      childOutput('database', 'psql', ['-X', '-w', '-v', 'ON_ERROR_STOP=1', '-q'], {
        env: dbEnv, input: 'CREATE SCHEMA "' + schema + '";',
      })
      pgEnv = dbEnv
      u.searchParams.set('options', '-c search_path=' + schema)
      env.SOUSARC_QA_URL = u.toString()
    }
    await mkdir(maildir, { mode: 0o700 })
    childOutput('certificates', 'cargo', ['xtask', 'dev-certs', certs], { cwd: repo })
    for (const [role, names] of [
      ['authority', ['authority.pem', 'authority.key', 'client-ca.pem']],
      ['content', ['web.pem', 'web.key', 'authority-ca.pem', 'client.pem', 'client.key', 'public-ca.pem']],
    ] as const) {
      for (const name of names)
        await copyFile(join(certs, name), join(dir, configDir(role), 'tls', name))
    }
    const ports = new Set<number>()
    while (ports.size < 2) ports.add(await availablePort())
    const [authorityPort, webPort] = [...ports]
    const contentUrl = 'https://localhost:' + webPort
    const url = 'https://localhost:' + (publicPort ?? webPort)
    const mount = publicPath?.replace(/\/$/, '') ?? ''
    const base = url + mount
    const authority = 'https://localhost:' + authorityPort
    const relationLimit = maxRelationHops === undefined ? '' : 'max_relation_hops=' + maxRelationHops
    function logging(role: Role) {
      if (logInspection === 'trace') return '[logging]\nlevel="TRACE"\ndb_level="TRACE"\nconnection_level="TRACE"\n'
      if (logInspection !== 'mixed') return ''
      return role === 'authority'
        ? '[logging]\nlevel="DEBUG"\ndb_level="INFO"\nconnection_level="TRACE"\n'
        : '[logging]\nlevel="TRACE"\ndb_level="WARN"\nconnection_level="DEBUG"\n'
    }
    const authorityBody = logging('authority') + `[authority]
listen="127.0.0.1:${authorityPort}"
cert="tls/authority.pem"
key="tls/authority.key"
client_ca="tls/client-ca.pem"
${relationLimit}
${batchExport === undefined ? '' : 'batch_export_enabled=' + batchExport}
${authorityDictionary}
[storage]
driver="${backend}"
${backend === 'postgresql' ? 'url_env="SOUSARC_QA_URL"' : ''}
${images}[auth]
public_origin="${url}"
${mount ? 'public_path=' + JSON.stringify(mount) : ''}
rp_id="localhost"
${verifierProtocols === undefined ? '' : 'api_verifier.enabled=' + JSON.stringify(verifierProtocols)}
`
    await writeFile(contentFile, logging('content') + `[content]
listen="127.0.0.1:${webPort}"
cert="tls/web.pem"
key="tls/web.key"
authority_url="${authority}"
${publicPath === undefined ? '' : 'public_url=' + JSON.stringify(url + publicPath)}
authority_ca="tls/authority-ca.pem"
client_cert="tls/client.pem"
client_key="tls/client.key"
${contentDictionary}
[authority]
${relationLimit}
[images]
max_upload_bytes=33554432
`, { mode: 0o640 })
    let smtp: ChildProcess | undefined
    async function configureEmail(enabled: boolean) {
      if (smtp) {
        await stop(smtp)
        smtp = undefined
      }
      if (!enabled) {
        await writeFile(authorityFile, authorityBody, { mode: 0o640 })
        return
      }

      let smtpPort = await availablePort()
      while (ports.has(smtpPort)) smtpPort = await availablePort()
      await writeFile(authorityFile, authorityBody + `email_delivery_enabled=true
smtp_host="127.0.0.1"
smtp_port=${smtpPort}
smtp_tls=false
mail_from="sousarc@localhost.test"
`, { mode: 0o640 })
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
      throw Error('test.smtp.startup_failure')
    }
    await configureEmail(emailDelivery)
    const startAuthority = () =>
      run(authorityBin, ['serve', '--sousarc-root-dir', dir])
    let auth = startAuthority()
    const startContent = () => run(contentBin, ['--sousarc-root-dir', dir])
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
      // Startup also verifies the signatures and hashes of the deployed artifacts.
      for (let i = 0; i < 480; i++) {
        if (auth.exitCode !== null || content.exitCode !== null || startupErrors.has(auth) || startupErrors.has(content)) break
        if (
          (await status(contentUrl + mount + '/api/v1/auth/me', webCa).catch(() => 0)) === 401
        )
          return
        await delay(125)
      }
      throw startupErrors.get(auth) ?? startupErrors.get(content) ?? new Error('test.startup.failure')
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
        const owner = join(dir, dataDir('authority'), 'log-admin/owner')
        await writeFile(owner, user, { mode: 0o600, flag: 'wx' })
        try {
          childOutput('maintenance', authorityBin, [command, '--owner-file', '--sousarc-root-dir', dir], { env })
        } finally {
          await rm(owner)
        }
      } finally {
        if (backend === 'fjall') {
          auth = startAuthority()
          await ready()
        }
      }
    }
    async function seedEditorTags(ownerKey: string, workshopKey: string, bookKey: string, mode?: 'tree-order') {
      // 依存の中間生成物はワークスペースで共有し、実行するバイナリはこの試験だけが配置する。
      const fixture = join(dir, 'editor-e2e-tags' + suffix)
      await copyFile(editorTagBinary(), fixture, constants.COPYFILE_FICLONE)
      await restart(async () => {
        const args = [backend, ownerKey, workshopKey, bookKey]
        if (mode) args.push('--tree-order')
        childOutput('fixture', fixture, args, { cwd: dir, env })
      })
    }
    return {
      // url is the browser origin. base includes the deployment path.
      url,
      base,
      contentUrl,
      publicCa: join(certs, 'public-ca.pem'),
      // Watch the current pair only. Normal tests can deliberately restart a server.
      waitForServerExit: () => Promise.race([auth, content].map(async child => {
        if (child.exitCode === null && child.signalCode === null) await once(child, 'exit')
      })),
      maildir,
      async stopForLogInspection() {
        if (!logInspection) throw new Error('test.log_inspection.disabled')
        await stop(content)
        await stop(auth)
        if (content.exitCode !== 0 || auth.exitCode !== 0) throw new Error('test.log_inspection.shutdown')
        if (unexpectedOutput) throw new Error('test.log_inspection.process_output')
        return join(dir, 'var/log/sousarc')
      },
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
    await close().catch(() => { throw new Error('test.cleanup.failure') })
    if (error instanceof ListenConflict) throw error
    throw new Error('test.startup.failure')
  }
}
