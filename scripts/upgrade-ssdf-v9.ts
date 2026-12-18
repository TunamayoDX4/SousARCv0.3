import { upgradeSsdfV9 } from '../web/src/migration/ssdfV9.ts'

try {
  const chunks: Buffer[] = []
  for await (const chunk of process.stdin) chunks.push(Buffer.from(chunk))
  const body = await upgradeSsdfV9(JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(Buffer.concat(chunks))))
  process.stdout.write(JSON.stringify(body) + '\n')
} catch {
  // Parser and validation errors may contain parts of the stored document.
  process.stderr.write('SSDF v9 conversion failed\n')
  process.exitCode = 1
}
