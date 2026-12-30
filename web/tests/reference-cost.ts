// Run after build:wasm with the native example's --web output on stdin.
import './standaloneDiagnostics.ts'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { decode, initSync, ReferenceSession } from '../src/generated/sousarc_ssdf.js'
import type { EditableBody } from '../src/reader/types.ts'
import type { ReferenceSource, ReferenceStep } from '../src/references/types.ts'

type Input = { key: string; wire: number[]; sources: ReferenceSource[]; formula: string; copies: number }

function median(run: () => unknown) {
  for (let i = 0; i < 50; i++) run()
  const times = Array.from({ length: 101 }, () => {
    const start = performance.now()
    run()
    return (performance.now() - start) * 1000
  })
  return times.sort((a, b) => a - b)[50].toFixed(2)
}

const wasm = new URL('../src/generated/sousarc_ssdf_bg.wasm', import.meta.url)
const { memory } = initSync({ module: readFileSync(wasm) })
const cases: Input[] = readFileSync(0, 'utf8').trim().split('\n').map(line => JSON.parse(line))
assert.equal(cases.length, 5)
console.log('docs copies batches results.json memory.bytes | median us: decode session')
for (const { key, wire, sources, formula, copies } of cases) {
  const bytes = Uint8Array.from(wire)
  const read = () => decode('document', bytes) as EditableBody
  const body = read()
  const refs = body['doc-root'].children.filter(node => node.type === 'block_reference')
  const preview = () => {
    const session = new ReferenceSession(key, body, refs)
    try {
      const first: ReferenceStep = session.step([])
      const last: ReferenceStep = first.needed.length ? session.step(sources) : first
      return { requested: first.needed, last }
    } finally {
      session.free()
    }
  }

  const { requested, last } = preview()
  assert.deepEqual(requested, sources.map(row => row.key))
  assert.deepEqual(last.needed, [])
  assert.equal(refs.length, sources.length * copies * 4)
  assert.equal(Object.keys(last.results).length, refs.length)
  for (const node of refs) {
    const result = last.results[node.key]
    assert.equal(result.issue, undefined)
    assert.equal(result.document, node.ref.document)
    if (node.ref.kind === 'import') assert.match(JSON.stringify(result.blocks), /隊長は青葉/)
    if (node.ref.kind === 'snippet') assert.match(JSON.stringify(result.blocks), /出典　設定資料/)
    if (node.ref.kind === 'index') assert.deepEqual(result.headings?.map(h => h.title), ['北部', '港'])
    if (node.ref.kind !== 'retrieve') continue
    const table = result.blocks[0]
    assert.equal(table.type, 'table')
    const cell = table.body.rows[0].cols[0]
    assert.equal(cell.type, 'table_cell')
    const value = cell.children[0]
    assert.equal(value.type, 'text')
    assert.equal(value.text, formula)
  }
  const decodeUs = median(read)
  const sessionUs = median(preview)
  console.log(sources.length, copies, Number(requested.length > 0),
    Buffer.byteLength(JSON.stringify(last.results)), memory.buffer.byteLength, '|', decodeUs, sessionUs)
}
