import { spawnSync } from 'node:child_process'

function run(stage, args) {
  const result = spawnSync(process.execPath, args, { stdio: 'ignore' })
  if (result.status !== 0) {
    process.stderr.write('mock.build.' + stage + '.failure\n')
    process.exit(result.status ?? 1)
  }
}

run('typescript', ['node_modules/typescript/bin/tsc', '-b'])
run('vite', ['node_modules/vite/bin/vite.js', 'build', ...process.argv.slice(2)])
