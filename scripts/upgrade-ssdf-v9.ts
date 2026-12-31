// This converter's stdout is a private protocol with the migration process.
export {}
const limit = 512 * 1024 * 1024

function fail() {
  process.exitCode = 1
  process.stderr.write('SSDF v9 conversion failed\n')
}

process.stderr.on('error', () => { process.exitCode = 1 })
process.stdout.on('error', fail)
try {
  if (process.stdout.isTTY) throw new Error()
  const { needsSsdfV9Upgrade, upgradeSsdfV9 } = await import('../web/src/migration/ssdfV9.ts')
  const chunks: Buffer[] = []
  let size = 0
  for await (const chunk of process.stdin) {
    size += chunk.length
    if (size > limit) throw new Error()
    chunks.push(chunk)
  }
  const input = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(Buffer.concat(chunks)))
  if (process.argv.includes('--require-upgrade') && !needsSsdfV9Upgrade(input)) throw new Error()
  const output = JSON.stringify(await upgradeSsdfV9(input))
  if (Buffer.byteLength(output) >= limit) throw new Error()
  process.stdout.write(output + '\n')
} catch {
  fail()
}
