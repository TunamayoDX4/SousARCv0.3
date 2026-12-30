import { spawnSync } from 'node:child_process'

function run(stage, command, args) {
  const result = spawnSync(command, args, { stdio: 'ignore' })
  if (result.status !== 0) {
    process.stderr.write('build.' + stage + '.failure\n')
    process.exit(result.status ?? 1)
  }
}

const [target, ...options] = process.argv.slice(2)
const node = process.execPath
const tsc = 'node_modules/typescript/bin/tsc'
const vite = 'node_modules/vite/bin/vite.js'
switch (target) {
  case 'web':
    run('toolbar', node, ['src/editor/toolbarConfig.ts'])
    run('wasm', node, ['scripts/build-wasm.mjs'])
    run('typescript', node, [tsc, '--noEmit'])
    run('web', node, [vite, 'build', '--config', 'bookSearch.vite.config.ts', ...options])
    break
  case 'fido2':
    run('fido2_wasm', 'wasm-pack', ['build', '../crates/webauthn', '--dev', '--target', 'web',
      '--out-dir', '../../web/fido2/generated', '--', '--locked'])
    run('fido2_typescript', node, [tsc, '-p', 'fido2/tsconfig.json'])
    run('fido2', node, [vite, 'build', 'fido2', ...options])
    break
  case 'test':
    run('test_typescript', node, [tsc, '-p', 'tsconfig.test.json', ...options])
    break
  default:
    process.stderr.write('build.invalid_target\n')
    process.exitCode = 1
}
