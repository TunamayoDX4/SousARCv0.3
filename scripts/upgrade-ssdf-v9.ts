import { needsSsdfV9Upgrade, upgradeSsdfV9 } from '../web/src/migration/ssdfV9.ts'

try {
  const chunks: Buffer[] = []
  for await (const chunk of process.stdin) chunks.push(Buffer.from(chunk))
  const input = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(Buffer.concat(chunks)))
  if (process.argv.includes('--require-upgrade') && !needsSsdfV9Upgrade(input)) {
    throw new Error('Not a recognized legacy document')
  }
  const body = await upgradeSsdfV9(input)
  process.stdout.write(JSON.stringify(body) + '\n')
} catch {
  // Parser and validation errors may contain parts of the stored document.
  process.stderr.write('SSDF v9 conversion failed\n')
  process.exitCode = 1
}
