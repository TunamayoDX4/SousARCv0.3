import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  creationDescriptions, emptyDescriptions, meterState, overviewLimit, overviewProblem, summaryLimit, summaryProblem,
} from '../src/descriptions.ts'

test('warns at 80% of either limit and rejects only values above it', () => {
  for (const [limit, warning] of [[summaryLimit, 64], [overviewLimit, 480]]) {
    assert.equal(meterState(warning - 1, limit), 'normal')
    assert.equal(meterState(warning, limit), 'near')
    assert.equal(meterState(limit, limit), 'near')
    assert.equal(meterState(limit + 1, limit), 'over')
  }
  assert.equal(summaryProblem('要約', summaryLimit), '')
  assert.match(summaryProblem('要約', summaryLimit + 1), /80/)
  assert.equal(overviewProblem(overviewLimit), '')
  assert.match(overviewProblem(overviewLimit + 1), /600/)
})

test('treats all server-recognized line breaks as invalid for the plain summary', () => {
  for (const newline of ['\n', '\r', '\u000b', '\u000c', '\u0085', '\u2028', '\u2029']) {
    assert.match(summaryProblem('一行目' + newline + '二行目', 0), /1行/)
  }
  assert.equal(summaryProblem('文字と\t余白', 12), '')
})

test('creation includes only supplied descriptions and preserves Markdown source whitespace', () => {
  assert.deepEqual(creationDescriptions(emptyDescriptions), {})
  assert.deepEqual(creationDescriptions({ ...emptyDescriptions, short_summary: '要約' }), { short_summary: '要約' })
  assert.deepEqual(creationDescriptions({ ...emptyDescriptions, overview_markdown: '    code  \n' }), { overview_markdown: '    code  \n' })
})
