// Feed the native example's --web output on stdin. Use separate feature-enabled bindings.
import './standaloneDiagnostics.ts'
import assert from 'node:assert/strict'
import { isDeepStrictEqual } from 'node:util'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import type { EditableBody } from '../src/reader/types.ts'

function median(run: () => unknown) {
  for (let i = 0; i < 20; i++) run()
  const times = Array.from({ length: 51 }, () => {
    const start = performance.now()
    run()
    return (performance.now() - start) * 1000
  })
  return times.sort((a, b) => a - b)[25].toFixed(2)
}

const bindings = pathToFileURL(resolve(process.argv[2], 'sousarc_ssdf.js'))
const { initSync, measure_functions } = await import(bindings.href)
const { memory } = initSync({ module: readFileSync(new URL('./sousarc_ssdf_bg.wasm', bindings)) })
type Case = { name: string; body: EditableBody; indexed: unknown; direct: unknown; limited: boolean }
const cases: Case[] = readFileSync(0, 'utf8').trim().split('\n').map(line => JSON.parse(line))
assert.equal(cases.length, 9)
const names = new Set(['single', 'first', 'last', 'prefix', 'missing', 'aggregate', 'distinct', 'large', 'merged'])
console.log('case direct_us indexed_us memory_bytes')
for (const { name, body, indexed, direct, limited } of cases) {
  assert.ok(names.delete(name))
  const run = (scan: boolean) => measure_functions(body, scan)
  assert.ok(isDeepStrictEqual(run(true), direct), name)
  assert.ok(isDeepStrictEqual(run(false), indexed), name)
  const scan = limited ? '-' : median(() => run(true))
  console.log(name, scan, median(() => run(false)), memory.buffer.byteLength)
}
