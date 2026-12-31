import { spawn } from 'node:child_process'
import { createInterface } from 'node:readline'

const server = spawn('cargo', ['run', '--locked', '-p', 'sousarc-webauthn', '--example', 'preflight'], {
  stdio: ['ignore', 'pipe', 'ignore'],
})
const output = createInterface({ input: server.stdout })
output.on('line', line => {
  const address = /^SousARC FIDO2 事前検証  (http:\/\/localhost:\d{1,5}\/)$/u.exec(line)
  if (address) process.stdout.write('SousARC FIDO2 事前検証  ' + address[1] + '\n')
})
server.once('close', code => {
  process.exitCode = code ?? 1
  if (process.exitCode !== 0) process.stderr.write('fido2.server.failure\n')
})
server.once('error', () => { process.exitCode = 1 })
