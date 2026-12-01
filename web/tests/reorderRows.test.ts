import assert from 'node:assert/strict'
import test from 'node:test'
import { parentPath, reorderRows, rowPlacement, tagBoundaryMove, treeMove } from '../src/reader/reorderRows.ts'
import type { Entry, Tree } from '../src/reader/types.ts'

const workshop = { key: 'workshop', id: 'ws', title: '資料' }

function entry(key: string, kind: Entry['kind'], parent: string | null = null, scope: Entry['scope'] = null): Entry {
  return { key, title: key, id: null, kind, parent, scope, workshop: workshop.key }
}

const tree: Tree = { workshop, entries: [
  entry('B', 'book'), entry('B2', 'page', 'B'), entry('B21', 'page', 'B2'),
  entry('BT', 'tag', 'B', 'book'), entry('BT2', 'tag', 'B', 'book'),
  entry('B1', 'page', 'B'), entry('A', 'book'), entry('A1', 'page', 'A'), entry('A11', 'page', 'A1'),
  entry('WS1', 'tag', null, 'workshop'), entry('WS2', 'tag', null, 'workshop'),
  entry('G', 'tag', null, 'global'), { ...entry('別の本', 'book'), workshop: 'other' },
], order_versions: [
  { parent: null, kind: 'book', revision: '002' },
  { parent: 'B', kind: 'page', revision: '版-α' },
  { parent: 'A1', kind: 'page', revision: '版-β' },
  { parent: 'A11', kind: 'page', revision: '空のグループの版' },
] }
const rows = reorderRows(tree)

test('単独の兄弟も元の親と版を保ち、Global Tagと別WorkShopの行を操作対象から除く', () => {
  assert.deepEqual(rows.get('A')?.siblings.map(item => item.key), ['B', 'A'])
  assert.equal(rows.get('A')?.revision, '002')
  assert.deepEqual(rows.get('B1')?.siblings.map(item => item.key), ['B2', 'B1'])
  assert.equal(rows.get('B1')?.index, 1)
  assert.equal(rows.get('B1')?.revision, '版-α')
  assert.deepEqual(rows.get('B21')?.siblings.map(item => item.key), ['B21'])
  assert.equal(rows.get('WS1')?.revision, '0')
  assert.equal(rows.has('G'), false)
  assert.equal(rows.has('別の本'), false)
})

test('Page同士は行の上下各25%と中央50%、Book上のどの位置でも子Pageの末尾', () => {
  const page = rows.get('A1')!.entry
  const book = rows.get('A')!.entry
  const placements = (target: Entry) => [0, 0.249, 0.25, 0.5, 0.749, 0.75, 0.999]
    .map(fraction => rowPlacement(page, target, fraction))
  assert.deepEqual(placements(page), ['before', 'before', 'last', 'last', 'last', 'after', 'after'])
  assert.deepEqual(placements(book), Array(7).fill('last'))
  for (const outside of [-0.01, 1, 1.1, NaN]) assert.equal(rowPlacement(page, book, outside), null)
})

test('BookとLocal Tagは行を上下に二分し、同種の兄弟間だけで並べ替える', () => {
  for (const [source, target, revision] of [['A', 'B', '002'], ['WS2', 'WS1', '0'], ['BT2', 'BT', '0']]) {
    assert.equal(rowPlacement(rows.get(source)!.entry, rows.get(target)!.entry, 0.499), 'before')
    assert.equal(rowPlacement(rows.get(source)!.entry, rows.get(target)!.entry, 0.5), 'after')
    assert.deepEqual(treeMove(rows, rows.get(source)!, target, 'before'), {
      source_key: source, anchor_key: target, placement: 'before', base_revision: revision,
    })
    assert.equal(treeMove(rows, rows.get(source)!, target, 'last'), null)
  }
  assert.equal(treeMove(rows, rows.get('WS1')!, 'BT', 'before'), null)
  assert.equal(treeMove(rows, rows.get('A')!, 'A1', 'after'), null)
})

test('同じ親のPageの前後は従来の並べ替えで、すでに同じ位置なら送信しない', () => {
  assert.deepEqual(treeMove(rows, rows.get('B2')!, 'B1', 'after'), {
    source_key: 'B2', anchor_key: 'B1', placement: 'after', base_revision: '版-α',
  })
  assert.equal(treeMove(rows, rows.get('B2')!, 'B1', 'before'), null)
  assert.equal(treeMove(rows, rows.get('B1')!, 'B2', 'after'), null)
})

test('文書とLocal Tagの間のドロップは行全体で受け付け、最初のLocal Tagの上に境界を示す', () => {
  const drop = (source: string, target: string) => tagBoundaryMove(rows, rows.get(source)!, rows.get(target)!)
  for (const [source, target] of [['B21', 'BT2'], ['B', 'WS2'], ['BT2', 'B21'], ['WS2', 'A11']]) {
    for (const fraction of [0, 0.5, 0.999]) {
      assert.equal(rowPlacement(rows.get(source)!.entry, rows.get(target)!.entry, fraction), 'tag-boundary')
    }
  }
  for (const source of ['B21', 'A11']) {
    const move = drop(source, 'BT2')!
    assert.equal(move.firstTag.key, 'BT')
    assert.deepEqual(move.input, {
      source_key: source, source_parent_key: source === 'B21' ? 'B2' : 'A1',
      destination_parent_key: 'B', anchor_key: null, placement: 'last',
      source_revision: source === 'B21' ? '0' : '版-β', destination_revision: '版-α',
    })
  }
  assert.deepEqual(drop('B', 'WS2')?.input, {
    source_key: 'B', anchor_key: 'A', placement: 'after', base_revision: '002',
  })
  for (const [source, target, first] of [['BT2', 'B', 'BT'], ['BT2', 'B21', 'BT'], ['WS2', 'A11', 'WS1']]) {
    const move = drop(source, target)!
    assert.equal(move.firstTag.key, first)
    assert.deepEqual(move.input, { source_key: source, anchor_key: first, placement: 'before', base_revision: '0' })
  }
  for (const [source, target] of [['B21', 'WS2'], ['B', 'BT2'], ['BT2', 'A11'], ['B1', 'BT2'], ['A', 'WS2'], ['BT', 'B21']]) {
    assert.equal(drop(source, target), null)
  }
})

test('ドラッグ開始後に移動元の親・順番・版が変わったら、更新後の行を移動しない', () => {
  const initial: Tree = { workshop, entries: [
    entry('A', 'book'), entry('B', 'book'), entry('P', 'page', 'A'), entry('Q', 'page', 'A'),
  ] }
  const picked = reorderRows(initial).get('P')!
  const reparented = initial.entries.map(e => e.key === 'P' ? { ...e, parent: 'B' } : e)
  const reordered = [...initial.entries.slice(0, 2), initial.entries[3], initial.entries[2]]
  const removed = initial.entries.filter(e => e.key !== 'P')
  const revised = [{ parent: 'A', kind: 'page' as const, revision: '更新後' }]
  for (const refreshed of [
    { ...initial, entries: reparented }, { ...initial, entries: reordered }, { ...initial, entries: removed },
    { ...initial, order_versions: revised },
  ]) {
    const latest = reorderRows(refreshed)
    assert.equal(treeMove(latest, picked, 'B', 'last'), null)
    assert.equal(treeMove(latest, picked, 'Q', 'after'), null)
  }
  assert.deepEqual(treeMove(reorderRows(initial), picked, 'Q', 'after'), {
    source_key: 'P', anchor_key: 'Q', placement: 'after', base_revision: '0',
  })
})

test('別のBook配下の前後は元の親・移動先の親・アンカーと両方の兄弟グループの版を送る', () => {
  for (const placement of ['before', 'after'] as const) {
    assert.deepEqual(treeMove(rows, rows.get('B1')!, 'A11', placement), {
      source_key: 'B1', source_parent_key: 'B', destination_parent_key: 'A1', anchor_key: 'A11',
      placement, source_revision: '版-α', destination_revision: '版-β',
    })
  }
  assert.deepEqual(parentPath(rows, 'A11'), ['A11', 'A1', 'A'])
})

test('子Pageを末尾へ移すときは空・同じ親・版のない親でも移動先の子グループの版を送る', () => {
  for (const [target, revision] of [['A11', '空のグループの版'], ['B', '版-α'], ['A', '0'], ['B1', '0']]) {
    assert.deepEqual(treeMove(rows, rows.get('B2')!, target, 'last'), {
      source_key: 'B2', source_parent_key: 'B', destination_parent_key: target, anchor_key: null,
      placement: 'last', source_revision: '版-α', destination_revision: revision,
    })
  }
  assert.deepEqual(treeMove(rows, rows.get('A1')!, 'B', 'last'), {
    source_key: 'A1', source_parent_key: 'A', destination_parent_key: 'B', anchor_key: null,
    placement: 'last', source_revision: '0', destination_revision: '版-α',
  })
})

test('自分自身・子孫・Tag・別WorkShopへのPage移動を拒む', () => {
  for (const target of ['B2', 'B21', 'BT', 'WS1', 'G', '別の本']) {
    for (const placement of ['before', 'after', 'last'] as const) {
      assert.equal(treeMove(rows, rows.get('B2')!, target, placement), null, `${target} ${placement}`)
    }
  }
  assert.equal(treeMove(rows, rows.get('B2')!, 'A', 'before'), null)
})

test('旧形式のツリーで見えていない親を区別し、親が欠落・循環する場所への付け替えを拒む', () => {
  const legacy = reorderRows({ workshop, entries: [
    entry('A1', 'page', '非表示A'), entry('B1', 'page', '非表示B'), entry('A2', 'page', '非表示A'),
    entry('C', 'book'), entry('C1', 'page', 'C'), entry('D1', 'page', 'D2'), entry('D2', 'page', 'D1'),
    entry('親のないPage', 'page'), entry('入れ子のBook', 'book', 'C'), entry('親のないBookタグ', 'tag', null, 'book'),
  ] })
  assert.deepEqual(legacy.get('A1')?.siblings.map(item => item.key), ['A1', 'A2'])
  assert.deepEqual(treeMove(legacy, legacy.get('A1')!, 'A2', 'after'), {
    source_key: 'A1', anchor_key: 'A2', placement: 'after', base_revision: '0',
  })
  assert.equal(treeMove(legacy, legacy.get('A1')!, 'B1', 'before'), null)
  assert.equal(treeMove(legacy, legacy.get('C1')!, 'A1', 'last'), null)
  assert.equal(treeMove(legacy, legacy.get('C1')!, 'D1', 'last'), null)
  for (const key of ['親のないPage', '入れ子のBook', '親のないBookタグ']) assert.equal(legacy.has(key), false)
})
