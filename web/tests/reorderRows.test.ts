import assert from 'node:assert/strict'
import test from 'node:test'
import { reorderRows } from '../src/reader/reorderRows.ts'
import type { Entry, Tree } from '../src/reader/types.ts'

const workshop = { key: 'workshop', id: 'ws', title: '資料' }

function entry(key: string, kind: Entry['kind'], parent: string | null = null, scope: Entry['scope'] = null): Entry {
  return { key, title: key, id: null, kind, parent, scope, workshop: workshop.key }
}

test('同じWorkShop・親・種類の順序と不透明な版を保持し、単独の行とGlobal Tagは並べ替えから除く', () => {
  const tree: Tree = { workshop, entries: [
    entry('B', 'book'), entry('B2', 'page', 'B'), entry('B21', 'page', 'B2'),
    entry('BT', 'tag', 'B', 'book'), entry('B1', 'page', 'B'), entry('A', 'book'),
    entry('WS1', 'tag', null, 'workshop'), entry('WS2', 'tag', null, 'workshop'),
    entry('G1', 'tag', null, 'global'), entry('G2', 'tag', null, 'global'),
    { ...entry('別の本', 'book'), workshop: 'other' },
  ], order_versions: [
    { parent: null, kind: 'book', revision: '002' },
    { parent: 'B', kind: 'page', revision: '版-α' },
  ] }
  const rows = reorderRows(tree)
  assert.deepEqual([...rows.keys()].sort(), ['A', 'B', 'B1', 'B2', 'WS1', 'WS2'])
  assert.deepEqual(rows.get('A')?.siblings.map(item => item.key), ['B', 'A'])
  assert.equal(rows.get('A')?.revision, '002')
  assert.deepEqual(rows.get('B1')?.siblings.map(item => item.key), ['B2', 'B1'])
  assert.equal(rows.get('B1')?.index, 1)
  assert.equal(rows.get('B1')?.revision, '版-α')
  assert.equal(rows.get('WS1')?.revision, '0')
})

test('旧形式のツリーでも表示上のルートに集まった異なる親のPageは混ぜない', () => {
  const rows = reorderRows({ workshop, entries: [
    entry('A1', 'page', '非表示A'), entry('B1', 'page', '非表示B'), entry('A2', 'page', '非表示A'),
  ] })
  assert.deepEqual(rows.get('A1')?.siblings.map(item => item.key), ['A1', 'A2'])
  assert.equal(rows.get('A1')?.revision, '0')
  assert.equal(rows.has('B1'), false)
})
