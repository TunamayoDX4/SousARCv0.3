import { spawnSync } from 'node:child_process'

const profile = process.env.SOUSARC_WASM_PROFILE ?? 'release'
if (profile !== 'debug' && profile !== 'release') {
  process.stderr.write('build.wasm.invalid_profile\n')
  process.exit(1)
}

const result = spawnSync('wasm-pack', [
  'build', '../crates/ssdf', profile === 'release' ? '--release' : '--dev',
  '--target', 'web', '--out-dir', '../../web/src/generated', '--', '--locked',
], { stdio: 'ignore' })

process.exitCode = result.status ?? 1
if (process.exitCode !== 0) process.stderr.write('build.wasm.failure\n')
