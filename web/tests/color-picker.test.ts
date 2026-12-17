import assert from 'node:assert/strict'
import { test } from 'node:test'
import { colorCandidate, standardColorPalette } from '../src/widgets/colorPickerModel.ts'

test('the standard palette has 24 individually named, distinct opaque colors', () => {
  assert.equal(standardColorPalette.colors.length, 24)
  assert.equal(new Set(standardColorPalette.colors.map(({ label }) => label)).size, 24)
  assert.equal(new Set(standardColorPalette.colors.map(({ color }) => color)).size, 24)
  for (const { label, color } of standardColorPalette.colors) {
    assert.ok(label.trim())
    assert.match(color, /^#[0-9a-f]{6}$/)
  }
})

test('HEX candidates normalize to lowercase SSDF colors', () => {
  assert.equal(colorCandidate('#3366cc'), '#3366cc')
  assert.equal(colorCandidate(' #FfF0aA '), '#fff0aa')
  assert.equal(colorCandidate('00FFAA'), '#00ffaa')
  assert.equal(colorCandidate('#AbC'), '#aabbcc')
  assert.equal(colorCandidate('36C'), '#3366cc')
})

test('only an explicit removal yields a null candidate', () => {
  assert.equal(colorCandidate(null), null)
  for (const draft of [undefined, '', '#', '#ab', '#1234', '#12345', '#aabbccdd', '#12345g', 'red', 'rgb(1 2 3)', '##123456']) {
    assert.equal(colorCandidate(draft), undefined, draft)
  }
})
