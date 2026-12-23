import assert from 'node:assert/strict'
import { test } from 'node:test'
import { switchOutput, type BodyDraft } from '../src/editor/bodyFunctionDraft.ts'
import { calculatedOutput, placeholderOutput } from '../src/editor/bodyFunctions.ts'
import { regionIssue, resultExpression, type BodyFunction } from '../src/editor/functionRegion.ts'
import { newKey } from '../src/editor/schema.ts'

function start(): BodyDraft {
  const a = { ...placeholderOutput(), name: '元' }
  const region: BodyFunction = { type: 'block_function', key: newKey(), outputs: [a] }
  return { region, key: a.key, source: a.formula.source, pending: new Map() }
}

test('new output can be left unnamed and revisited without committing the temporary 0', () => {
  const first = start()
  const b = placeholderOutput()
  const region = { ...first.region, outputs: [...first.region.outputs, b] }
  const second = switchOutput(first, region, b.key)
  assert.equal(second.source, '')
  assert.ok(regionIssue(region))
  const back = switchOutput(second, region, first.key)
  assert.ok(back)
  assert.equal(back.pending.get(b.key), '')
  const renamed = { ...region, outputs: [region.outputs[0], { ...b, name: '次' }] }
  assert.equal(regionIssue(renamed), undefined)
  const revisited = switchOutput(back, renamed, b.key)
  assert.equal(revisited.source, '')
  const zero = switchOutput({ ...revisited, source: '0' }, renamed, first.key)
  assert.equal(zero.pending.size, 0)
})

test('a failed result reference survives switching, changing the producer type, and reordering', () => {
  const first = start()
  const a = first.region.outputs[0]
  const b = { ...placeholderOutput(), name: '利用' }
  const region = { ...first.region, outputs: [a, b] }
  const source = resultExpression(region, { ...a, kind: 'text' })
  const failure = { kind: 'error' as const, message: '型違い', start: 0, end: source.length }
  assert.equal(calculatedOutput(b, source, { results: { [b.key]: failure } }), undefined)
  const consumer = { ...first, region, key: b.key, source }
  const producer = switchOutput(consumer, region, a.key)
  assert.ok(producer)
  assert.equal(producer.pending.get(b.key), source)
  const result = { kind: 'text' as const, text: '名前' }
  const converted = calculatedOutput(a, '"名前"', { languageVersion: 1, results: { [a.key]: result } })!
  const reordered = { ...region, outputs: [b, converted] }
  const restored = switchOutput({ ...producer, source: converted.formula.source }, reordered, b.key)
  assert.equal(restored.pending.size, 0)
  assert.equal(restored.source, source)
  const repaired = calculatedOutput(b, restored.source, { languageVersion: 3, results: { [b.key]: result } })!
  assert.deepEqual(repaired.formula, { language_version: 3, source })
  assert.equal(repaired.kind, 'text')
  assert.equal(repaired.key, b.key)
})
