import { execFile, execFileSync } from 'node:child_process'
import { promisify } from 'node:util'

// Pass the toolchain settings explicitly. Test credentials belong only to the child that needs them.
export function toolEnv() {
  const env: NodeJS.ProcessEnv = {}
  for (const name of ['PATH', 'SystemRoot', 'HOME', 'USERPROFILE', 'TEMP', 'TMP', 'TMPDIR', 'CARGO_HOME',
    'RUSTUP_HOME', 'RUSTUP_TOOLCHAIN', 'CARGO_TARGET_DIR', 'CARGO_PROFILE_DEV_DEBUG', 'CARGO_PROFILE_TEST_DEBUG',
    'CARGO_INCREMENTAL', 'CARGO_BUILD_JOBS', 'CARGO_NET_OFFLINE', 'SOUSARC_WASM_PROFILE']) {
    if (process.env[name] !== undefined) env[name] = process.env[name]
  }
  return env
}

type Stage = 'build' | 'certificates' | 'database' | 'maintenance' | 'fixture' | 'mail' | 'archive'

export function childOutput(stage: Stage, command: string, args: string[], options: {
  cwd?: string; env?: NodeJS.ProcessEnv; input?: string | Buffer; maxBuffer?: number
} = {}) {
  try {
    return execFileSync(command, args, {
      env: toolEnv(), ...options, encoding: 'utf8', stdio: ['pipe', 'pipe', 'pipe'],
    })
  } catch {
    // The original error can include argv, stdout, stderr and the working directory.
    throw new Error('test.' + stage + '.failure')
  }
}

export async function verifyExternalApi(cwd: string, args: string[], token: string) {
  let output
  try {
    output = await promisify(execFile)('cargo', ['xtask', 'verify-external-api', ...args], {
      cwd, env: { ...toolEnv(), SOUSARC_EXTERNAL_API_TOKEN: token },
    })
  } catch {
    throw new Error('test.external_api.failure')
  }
  if (!output.stdout.includes('Public external API verification passed') ||
      output.stdout.includes(token) || output.stderr.includes(token)) {
    throw new Error('test.external_api.verification_failure')
  }
}
