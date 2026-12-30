import { spawn, execFileSync, type ChildProcess } from 'node:child_process'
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
      throw Error('配備物にはシンボリックリンクを使用できません: ' + from)
    await cp(from, join(root, artifact), {
      recursive: artifact === frontend,
      force: false,
      errorOnExist: true,
      mode: constants.COPYFILE_FICLONE,
      filter: async (path) => {
        const meta = await lstat(path)
        if (!meta.isDirectory() && !(meta.isFile() && meta.nlink === 1))
          throw Error('配備物にはリンクや特殊ファイルを使用できません: ' + path)
        return true
      },
    })
  }
  for (const role of roles) {
    await mkdir(join(root, configDir(role), 'tls'), { recursive: true, mode: 0o750 })
    for (const dir of [
      dataDir(role) + '/db',
      dataDir(role) + '/connect-keys/private',
      dataDir(role) + '/connect-keys/public',
      'var/log/sousarc/' + role,
      'var/cache/sousarc/' + role,
    ]) {
      await mkdir(join(root, dir), { recursive: true, mode: 0o700 })
    }
  }
  await mkdir(join(root, dataDir('authority'), 'images'), { mode: 0o700 })
  await mkdir(join(root, share, 'dictionaries'))
  return {
    authorityDictionary: await dictionarySetting(root, 'authority', dictionaries.authority),
    contentDictionary: await dictionarySetting(root, 'content', dictionaries.content),
  }
}

async function dictionarySetting(root: string, role: Role, path?: string): Promise<string> {
  if (!path) return ''
  if (!(await stat(join(path, 'metadata.json'))).isFile())
    throw Error('テスト用辞書の metadata.json が通常ファイルではありません: ' + path)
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
  const output = execFileSync('cargo', [
    'build', '--locked', '-p', 'sousarc-documents', '--example', name,
    '--message-format=json-render-diagnostics',
  ], { cwd: repo, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 16 * 1024 * 1024 })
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
export async function retryListenConflict<T>(launch: () => Promise<T>) {
  for (let attempt = 1; ; attempt++) {
    try {
      return await launch()
    } catch (error) {
      if (attempt === 3 || !(error instanceof Error) ||
          !error.message.startsWith('起動確認に失敗 ') ||
          !error.message.includes('別のプロセスがアドレスまたはポートを使用中です')) throw error
    }
  }
}

export function startHarness(backend: Backend, options: HarnessOptions = {}) {
  return retryListenConflict(() => launchHarness(backend, options))
}

async function launchHarness(
  backend: Backend,
  { publicPath, publicPort, emailDelivery = true, imageStorage, maxRelationHops, verifierProtocols, batchExport }: HarnessOptions,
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
    try {
      if (pgEnv) sql('DROP SCHEMA "' + schema + '" CASCADE;')
    } finally {
      await rm(dir, { recursive: true, force: true })
    }
  }
  try {
    const { authorityDictionary, contentDictionary } = await prepareHarnessRoot(
      env.SOUSARC_ROOT_DIR ?? join(repo, '.sousarc/dev'),
      dir,
      { authority: env.SOUSARC_TEST_SEARCH_DICTIONARY, content: env.SOUSARC_TEST_CONTENT_DICTIONARY },
    )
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
    const authorityBody = `[authority]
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
    await writeFile(contentFile, `[content]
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
      throw Error('SMTP の起動確認に失敗 ' + messages)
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
        if (auth.exitCode !== null || content.exitCode !== null) break
        if (
          (await status(contentUrl + mount + '/api/v1/auth/me', webCa).catch(() => 0)) === 401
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
          [command, '--owner', user, '--sousarc-root-dir', dir],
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
      const fixture = join(dir, 'editor-e2e-tags' + suffix)
      await copyFile(editorTagBinary(), fixture, constants.COPYFILE_FICLONE)
      await restart(async () => {
        const args = [backend, ownerKey, workshopKey, bookKey]
        if (mode) args.push('--tree-order')
        execFileSync(fixture, args, {
          cwd: dir, env, stdio: ['ignore', 'ignore', 'inherit'],
        })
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
