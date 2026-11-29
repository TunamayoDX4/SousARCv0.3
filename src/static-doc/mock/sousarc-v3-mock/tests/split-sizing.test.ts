import assert from 'node:assert/strict'
import { test } from 'node:test'
import { resizeAdjacentPanes } from '../src/app/ui/splitSizing.ts'
import type { AdjacentPaneSizes } from '../src/app/ui/splitSizing.ts'

const pair: AdjacentPaneSizes = {
  before: { type: 'fixed', basis: '16rem' },
  after: { type: 'flex', weight: 1 },
  beforePixels: 288, afterPixels: 600,
  beforeMinimum: 144, afterMinimum: 216,
}

test('a fixed pane takes space from its flexible neighbor', () => {
  assert.deepEqual(resizeAdjacentPanes(pair, 80), [
    { type: 'fixed', basis: 368 }, { type: 'flex', weight: 1 },
  ])
  assert.deepEqual(resizeAdjacentPanes({
    ...pair, before: pair.after, after: pair.before,
    beforePixels: 600, afterPixels: 288, beforeMinimum: 216, afterMinimum: 144,
  }, 80), [{ type: 'flex', weight: 1 }, { type: 'fixed', basis: 208 }])
})

test('both pane minimums limit the same gesture in either direction', () => {
  assert.deepEqual(resizeAdjacentPanes(pair, -1000)[0], { type: 'fixed', basis: 144 })
  assert.deepEqual(resizeAdjacentPanes(pair, 1000)[0], { type: 'fixed', basis: 672 })
})

test('two flexible panes keep their combined weight and acquire the requested ratio', () => {
  const [before, after] = resizeAdjacentPanes({
    ...pair, before: { type: 'flex', weight: 2 }, after: { type: 'flex', weight: 3 },
    beforePixels: 200, afterPixels: 300, beforeMinimum: 72, afterMinimum: 72,
  }, 100)
  assert.deepEqual([before, after], [{ type: 'flex', weight: 3 }, { type: 'flex', weight: 2 }])
})

test('two fixed panes preserve their total rendered size', () => {
  assert.deepEqual(resizeAdjacentPanes({ ...pair, after: { type: 'fixed', basis: 600 } }, -100), [
    { type: 'fixed', basis: 188 }, { type: 'fixed', basis: 700 },
  ])
})

test('responsive minimums can share a narrow container without changing either size', () => {
  assert.deepEqual(resizeAdjacentPanes({
    ...pair, beforePixels: 50, afterPixels: 50, beforeMinimum: 50, afterMinimum: 50,
  }, 200), [{ type: 'fixed', basis: 50 }, { type: 'flex', weight: 1 }])
  assert.deepEqual(pair.before, { type: 'fixed', basis: '16rem' })
})
