import assert from 'node:assert/strict'
import { test } from 'node:test'
import { canDrop, minimumSize, moveLayout, panes, removeFromLayout, resizeLayout, splitBounds, type Pane } from '../src/reader/layout.ts'

const base: Pane = { kind: 'pane', id: 1, active: 1, tabs: [1, 2, 3] }
const metrics = { leaf: { width: 220, height: 110 }, gap: 6 }

test('tab order, active neighbors, nested splits and collapse preserve every tab', () => {
  const reordered = moveLayout(base, 3, { kind: 'group', pane: 1, before: 1 })
  assert.deepEqual(panes(reordered)[0].tabs, [3, 1, 2])
  const right = moveLayout(reordered, 3, { kind: 'split', pane: 1, edge: 'right' })
  const rightPane = panes(right)[1]
  const mixed = moveLayout(right, 2, { kind: 'split', pane: rightPane.id, edge: 'bottom' })
  assert.deepEqual(panes(mixed).map(p => p.tabs), [[1], [3], [2]])
  assert.deepEqual(minimumSize(mixed, metrics), { width: 446, height: 226 })
  assert.equal(moveLayout(mixed, 3, { kind: 'split', pane: rightPane.id, edge: 'top' }), mixed)
  const joined = moveLayout(mixed, 2, { kind: 'group', pane: rightPane.id, before: 3 })
  assert.deepEqual(panes(joined).map(p => p.tabs), [[1], [2, 3]])
  assert.deepEqual(removeFromLayout(joined, 1), panes(joined)[1])
})

test('split fit includes the divider, handles collapsed sources and clamps nested equalization', () => {
  const target = { kind: 'split', pane: 1, edge: 'right' } as const
  assert.equal(canDrop(base, 3, target, { width: 445, height: 110 }, metrics), false)
  assert.equal(canDrop(base, 3, target, { width: 446, height: 110 }, metrics), true)
  const right = moveLayout(base, 3, target)
  assert.equal(canDrop(right, 3, { ...target, edge: 'top' }, { width: 446, height: 226 }, metrics), true)
  const nested = moveLayout(right, 2, { ...target, pane: panes(right)[1].id })
  assert.equal(nested.kind, 'split')
  if (nested.kind === 'split') {
    const resized = resizeLayout(nested, nested.id, 0.7)
    assert.equal(resized.kind, 'split')
    assert.equal(splitBounds(nested, { width: 680, height: 110 }, metrics).first, 228)
  }
})
