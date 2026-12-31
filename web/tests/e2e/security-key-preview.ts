/** Manual integration test. Start real, isolated servers without driving the user's browser. */
import '../standaloneDiagnostics.ts'
import { childOutput } from '../childProcess.ts'
import { X509Certificate } from 'node:crypto'
import { chmod, mkdir, mkdtemp, readFile, realpath, rm } from 'node:fs/promises'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { startHarness } from './harness.ts'

const root = fileURLToPath(new URL('../../../', import.meta.url))
const scratch = join(root, '.sousarc')
await mkdir(scratch, { recursive: true })
const build = await mkdtemp(join(await realpath(scratch), 'fido2-build-'))
let stopping = false
const stopped = new Promise<void>(resolve => {
  function stop() {
    stopping = true
    resolve()
  }
  process.on('SIGINT', stop)
  process.on('SIGTERM', stop)
  process.on('SIGHUP', stop)
})

try {
  // Always use this checkout, even if a regular development server is running.
  delete process.env.SOUSARC_ROOT_DIR
  delete process.env.SOUSARC_TEST_SEARCH_DICTIONARY
  delete process.env.SOUSARC_TEST_CONTENT_DICTIONARY
  childOutput('build', 'cargo', ['xtask', 'dev-build', '--dest', build], { cwd: root })
  process.env.SOUSARC_ROOT_DIR = build
  if (!stopping) {
    const server = await startHarness('fjall', { emailDelivery: false })
    try {
      const ca = new X509Certificate(await readFile(server.publicCa))
      console.log('\nSousARC v0.3 の実機確認用サーバーが起動しました。')
      console.log('試験専用のブラウザープロファイルで、次の公開 CA だけを信頼してください。')
      console.log('公開 CA   ', server.publicCa)
      console.log('SHA-256   ', ca.fingerprint256)
      console.log('統合検証  ', server.url + '/')
      console.log('試験用の利用者 ID で新規登録し、セキュリティキーで再ログインしてください。')
      console.log('Ctrl+C で終了します。試験用 DB と証明書を削除します。')
      await Promise.race([stopped, server.waitForServerExit()])
      if (!stopping) throw Error('試験用サーバーが予期せず終了しました。')
    } finally {
      await server.close()
    }
  }
} finally {
  // dev-build makes the signing directories owner read/execute only.
  // Grant owner write for removal only inside this disposable build.
  if (process.platform !== 'win32') {
    for (const owner of ['', 'authority', 'content']) {
      const dir = join(build, 'usr/share/sousarc/keys', owner, 'private')
      try {
        if (await realpath(dir) === dir) await chmod(dir, 0o700)
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error
      }
    }
  }
  await rm(build, { recursive: true, force: true })
}
