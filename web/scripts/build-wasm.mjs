import { spawnSync } from 'node:child_process'

const profile = process.env.SOUSARC_WASM_PROFILE ?? 'release'
if (profile !== 'debug' && profile !== 'release') {
  throw new Error(`Invalid SSDF WASM build profile: ${profile}`)
}

const result = spawnSync('wasm-pack', [
  'build', '../crates/ssdf', profile === 'release' ? '--release' : '--dev',
  '--target', 'web', '--out-dir', '../../web/src/generated', '--', '--locked',
], { stdio: 'inherit' })

if (result.error) throw result.error
process.exitCode = result.status ?? 1
