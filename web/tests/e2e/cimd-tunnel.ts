import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { createServer } from 'node:http'
import { createInterface } from 'node:readline'
import { setTimeout as delay } from 'node:timers/promises'

const metadataPath = '/client.json'

function startTunnel(port: number) {
  const child = spawn('cloudflared', [
    'tunnel', '--no-autoupdate', '--url', 'http://127.0.0.1:' + port,
  ], {
    stdio: ['ignore', 'ignore', 'pipe'],
    env: { PATH: process.env.PATH, SystemRoot: process.env.SystemRoot },
  })
  const { promise, resolve, reject } = Promise.withResolvers<string>()
  const lines = createInterface({ input: child.stderr })
  lines.on('line', line => {
    const url = line.match(/https:\/\/[a-z0-9-]+\.trycloudflare\.com(?=\s|$)/)?.[0]
    if (url) resolve(url)
  })
  child.once('error', reject)
  const closed = new Promise<void>(done => child.once('close', () => {
    reject(Error('Quick Tunnel を開始できませんでした'))
    done()
  }))
  const timeout = setTimeout(() => reject(Error('Quick Tunnel の URL を取得できません')), 30_000)
  const origin = promise.finally(() => clearTimeout(timeout))
  const running = () => child.exitCode === null && child.signalCode === null
  async function stop() {
    if (!child.pid || !running()) return
    child.kill('SIGTERM')
    const timer = setTimeout(() => child.kill('SIGKILL'), 3000)
    await closed
    clearTimeout(timer)
  }
  return { origin, running, stop }
}

// A newly assigned URL took about a minute to serve metadata in a live run.
async function waitForMetadata(clientId: string, expected: string, running: () => boolean) {
  const deadline = Date.now() + 90_000
  let reason = ''
  while (Date.now() < deadline) {
    if (!running()) throw Error('公開 CIMD の確認中に Quick Tunnel が終了しました')
    try {
      const response = await fetch(clientId, { redirect: 'error', signal: AbortSignal.timeout(3000) })
      if (response.status === 200) {
        if (await response.text() === expected) return
        reason = 'メタデータが一致しません'
      } else {
        reason = 'HTTP ' + response.status
        await response.body?.cancel()
      }
    } catch (error) {
      reason = error instanceof Error && error.cause instanceof Error ? error.cause.message : String(error)
    }
    await delay(1000)
  }
  throw Error('Quick Tunnel 経由で公開 CIMD を確認できませんでした（' + reason + '）')
}

// One metadata origin for both DB projects. The callback and the SousARC
// servers have separate ports and are never forwarded to the public URL.
export default async function setup() {
  if (process.env.SOUSARC_TEST_CIMD_URL || process.env.SOUSARC_TEST_CIMD_CALLBACK_PATH) {
    throw Error('一時 CIMD と既存の URL・戻り先設定は併用できません')
  }
  let metadata: string | undefined
  const server = createServer((req, res) => {
    if (req.method !== 'GET' || req.url !== metadataPath || !metadata) {
      res.writeHead(404).end()
      return
    }
    res.writeHead(200, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' }).end(metadata)
  })
  let tunnel: ReturnType<typeof startTunnel> | undefined
  async function close() {
    delete process.env.SOUSARC_TEST_CIMD_URL
    server.close()
    server.closeAllConnections()
    await tunnel?.stop()
  }
  try {
    server.listen(0, '127.0.0.1')
    await once(server, 'listening')
    const address = server.address()
    if (!address || typeof address === 'string') throw Error('CIMD のポートを取得できません')
    tunnel = startTunnel(address.port)
    const clientId = (await tunnel.origin) + metadataPath
    metadata = JSON.stringify({
      client_id: clientId,
      client_name: 'SousARC OAuth test client',
      redirect_uris: ['http://127.0.0.1/'],
      grant_types: ['authorization_code', 'refresh_token'],
      response_types: ['code'],
      token_endpoint_auth_method: 'none',
      scope: 'documents:read images:read',
    })
    await waitForMetadata(clientId, metadata, tunnel.running)
    process.env.SOUSARC_TEST_CIMD_URL = clientId
    return close
  } catch (error) {
    await close()
    throw error
  }
}
