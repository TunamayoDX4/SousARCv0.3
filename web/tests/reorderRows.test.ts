import assert from 'node:assert/strict'
import test from 'node:test'
import { dropTreeMove, keyboardTreeMove, moveRoots, parentPath, reorderRows, rowPlacement, tagBoundaryMove, treeMove } from '../src/reader/reorderRows.ts'
import { groupEntries } from '../src/reader/tree.ts'
import { emptySelection, retainSelection, selectedBranches, selectRow, treeOrder } from '../src/reader/treeSelection.ts'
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
  const picked = moveRoots(legacy, { effective: new Set(), roots: [] }, 'A1')!
  assert.deepEqual(dropTreeMove(legacy, picked, legacy.get('A2')!, 0.95)?.input, {
    source_key: 'A1', anchor_key: 'A2', placement: 'after', base_revision: '0',
  })
  assert.equal(treeMove(legacy, legacy.get('A1')!, 'B1', 'before'), null)
  assert.equal(treeMove(legacy, legacy.get('C1')!, 'A1', 'last'), null)
  assert.equal(treeMove(legacy, legacy.get('C1')!, 'D1', 'last'), null)
  for (const key of ['親のないPage', '入れ子のBook', '親のないBookタグ']) assert.equal(legacy.has(key), false)
})

const plain = { ctrlKey: false, metaKey: false, shiftKey: false }
const ctrl = { ...plain, ctrlKey: true }
const shift = { ...plain, shiftKey: true }
const ordered = { workshop, entries: [
  entry('Book', 'book'), ...['A', 'B', 'C', 'D', 'E'].map(key => entry(key, 'page', 'Book')),
] }

test('ShiftとCtrl/Metaは別の基点の規則を使い、移動根は選択順によらず表示順になる', () => {
  const order = treeOrder(groupEntries(ordered.entries))
  const visible = order.map(row => row.key)
  const moveRows = reorderRows(ordered)
  const B = selectRow(emptySelection, visible, 'B', plain)
  const backwards = selectRow(B, visible, 'A', { ...ctrl, shiftKey: true })
  assert.deepEqual([...backwards.explicit], ['A', 'B'])
  assert.equal(backwards.anchor, 'B')
  const forwards = selectRow(backwards, visible, 'C', shift)
  assert.deepEqual([...forwards.explicit], ['B', 'C'])
  const reverseCtrl = selectRow(selectRow(emptySelection, visible, 'C', plain), visible, 'A', ctrl)
  assert.deepEqual([...reverseCtrl.explicit], ['C', 'A'])
  const toggled = selectRow(reverseCtrl, visible, 'C', { ...plain, metaKey: true })
  assert.deepEqual([...toggled.explicit], ['A'])
  assert.equal(toggled.anchor, 'C')
  assert.deepEqual([...selectRow(toggled, visible, 'E', shift).explicit], ['C', 'D', 'E'])

  const initial = ['A', 'B', 'C', 'D', 'E']
  for (const [selection, expected] of [
    [forwards, ['A', 'D', 'B', 'C', 'E']],
    [reverseCtrl, ['B', 'D', 'A', 'C', 'E']],
  ] as const) {
    const branches = selectedBranches(order, selection)
    const roots = moveRoots(moveRows, branches, 'C')!
    const input = dropTreeMove(moveRows, roots, moveRows.get('E')!, 0.1)?.input
    assert.ok(input && 'entries' in input)
    assert.equal(input.anchor_key, 'E')
    assert.equal(input.placement, 'before')
    const inserted = input.entries.map(source => source.source_key)
    const remaining = initial.filter(key => !inserted.includes(key))
    remaining.splice(remaining.indexOf(input.anchor_key!), 0, ...inserted)
    assert.deepEqual(remaining, expected)
  }
})

test('可視範囲は折りたたみを飛ばし、隠れた明示選択と消えた基点を区別する', () => {
  const groups = groupEntries(tree.entries)
  const full = treeOrder(groups)
  const visible = treeOrder(groups, new Set(['B2'])).map(row => row.key)
  const selected = selectRow(emptySelection, full.map(row => row.key), 'B21', plain)
  const reset = selectRow(selected, visible, 'B1', shift)
  assert.deepEqual([...reset.explicit], ['B1'])
  assert.equal(reset.anchor, 'B1')
  const range = selectRow(selectRow(emptySelection, visible, 'B2', plain), visible, 'B1', shift)
  assert.deepEqual([...range.explicit], ['B2', 'B1'])
  assert.ok(selectedBranches(full, range).effective.has('B21'))
  assert.equal(retainSelection(selected, new Set(full.map(row => row.key))), selected)
  assert.deepEqual(retainSelection(selected, new Set(visible)), emptySelection)
})

test('祖先を外すと明示選択した子だけが残り、暗黙のPageノブではBookの位置規則を使う', () => {
  const order = treeOrder(groupEntries(tree.entries))
  const visible = order.map(row => row.key)
  const book = selectRow(emptySelection, visible, 'B', plain)
  const child = selectRow(book, visible, 'B2', ctrl)
  const branches = selectedBranches(order, child)
  assert.deepEqual([...branches.effective], ['B', 'B2', 'B21', 'B1', 'BT', 'BT2'])
  assert.deepEqual(branches.roots, ['B'])
  const fromImplicitChild = moveRoots(rows, branches, 'B21')!
  assert.deepEqual(dropTreeMove(rows, fromImplicitChild, rows.get('A')!, 0.6)?.input, {
    source_key: 'B', anchor_key: 'A', placement: 'after', base_revision: '002',
  })
  assert.equal(dropTreeMove(rows, fromImplicitChild, rows.get('BT')!, 0.6), null)
  assert.deepEqual(moveRoots(rows, branches, 'A1')?.map(row => row.entry.key), ['A1'])
  const removed = selectRow(child, visible, 'B', ctrl)
  const remaining = selectedBranches(order, removed)
  assert.deepEqual([...remaining.effective], ['B2', 'B21'])
  assert.deepEqual(remaining.roots, ['B2'])
})

test('別親のPageを直接の親・版とともに送り、移動先と共有する兄弟版も含める', () => {
  const order = treeOrder(groupEntries(tree.entries))
  const selection = { explicit: new Set(['A11', 'B21', 'B1']), anchor: 'B1' }
  const roots = moveRoots(rows, selectedBranches(order, selection), 'A11')!
  const entries = [
    { source_key: 'B21', source_parent_key: 'B2', source_revision: '0' },
    { source_key: 'B1', source_parent_key: 'B', source_revision: '版-α' },
    { source_key: 'A11', source_parent_key: 'A1', source_revision: '版-β' },
  ]
  assert.deepEqual(dropTreeMove(rows, roots, rows.get('B2')!, 0.1)?.input, {
    entries, destination_parent_key: 'B', destination_revision: '版-α', anchor_key: 'B2', placement: 'before',
  })
  assert.deepEqual(dropTreeMove(rows, roots, rows.get('A')!, 0.5)?.input, {
    entries, destination_parent_key: 'A', destination_revision: '0', anchor_key: null, placement: 'last',
  })
  const intoEmpty = moveRoots(rows, selectedBranches(order, { ...selection, explicit: new Set(['B21', 'B1']) }), 'B1')!
  assert.deepEqual(dropTreeMove(rows, intoEmpty, rows.get('A11')!, 0.5)?.input, {
    entries: entries.slice(0, 2), destination_parent_key: 'A11', destination_revision: '空のグループの版',
    anchor_key: null, placement: 'last',
  })
})

test('混在・異なる所有元・到達不能・選択枝自身とその子孫へのドロップを全件拒否する', () => {
  const broken = { ...tree, entries: [...tree.entries, entry('orphan', 'page', 'missing')] }
  const moveRows = reorderRows(broken)
  const order = treeOrder(groupEntries(broken.entries))
  const pick = (...keys: string[]) => moveRoots(moveRows, selectedBranches(order, {
    explicit: new Set(keys), anchor: keys[0],
  }), keys[0])
  for (const keys of [['B2', 'A'], ['BT', 'WS1'], ['WS1', 'G'], ['B1', 'orphan'], ['B2', '別の本']]) {
    assert.equal(pick(...keys), null)
  }
  const roots = pick('B2', 'A11')!
  for (const key of ['B2', 'B21', 'A11', 'orphan', 'WS1']) {
    for (const fraction of [0.1, 0.5, 0.9]) assert.equal(dropTreeMove(moveRows, roots, moveRows.get(key)!, fraction), null)
  }
  assert.equal(dropTreeMove(moveRows, pick('B2', 'B1')!, moveRows.get('B')!, 0.5), null)
})

test('Alt＋矢印は全根を両端の外側へまとめて動かし、端や別親では送信しない', () => {
  const order = treeOrder(groupEntries(ordered.entries))
  const moveRows = reorderRows(ordered)
  const pick = (...keys: string[]) => moveRoots(moveRows, selectedBranches(order, {
    explicit: new Set(keys), anchor: keys[0],
  }), keys[0])!
  const roots = pick('D', 'B')
  for (const [up, anchor_key, placement] of [[true, 'A', 'before'], [false, 'E', 'after']] as const) {
    assert.deepEqual(keyboardTreeMove(moveRows, roots, up)?.input, {
      entries: ['B', 'D'].map(source_key => ({ source_key, source_parent_key: 'Book', source_revision: '0' })),
      destination_parent_key: 'Book', destination_revision: '0', anchor_key, placement,
    })
  }
  assert.equal(keyboardTreeMove(moveRows, pick('A', 'C'), true), null)
  assert.equal(keyboardTreeMove(moveRows, pick('B', 'E'), false), null)
  assert.equal(keyboardTreeMove(rows, [rows.get('B1')!, rows.get('A11')!], false), null)
})

test('Tag境界では表示用の先頭Tagを保ち、移動根を除いた兄弟をアンカーにする', () => {
  const extended = { ...tree, entries: [...tree.entries, entry('BT3', 'tag', 'B', 'book'), entry('C', 'book')] }
  const moveRows = reorderRows(extended)
  const order = treeOrder(groupEntries(extended.entries))
  const pick = (...keys: string[]) => moveRoots(moveRows, selectedBranches(order, {
    explicit: new Set(keys), anchor: keys[0],
  }), keys[0])!
  const tagMove = dropTreeMove(moveRows, pick('BT', 'BT3'), moveRows.get('B21')!, 0.5)!
  assert.equal(tagMove.firstTag?.key, 'BT')
  assert.deepEqual(tagMove.input, {
    entries: ['BT', 'BT3'].map(source_key => ({ source_key, source_parent_key: 'B', source_revision: '0' })),
    destination_parent_key: 'B', destination_revision: '0', anchor_key: 'BT2', placement: 'before',
  })
  const bookMove = dropTreeMove(moveRows, pick('C', 'B'), moveRows.get('WS2')!, 0.5)!
  assert.equal(bookMove.firstTag?.key, 'WS1')
  assert.deepEqual(bookMove.input, {
    entries: ['B', 'C'].map(source_key => ({ source_key, source_parent_key: null, source_revision: '002' })),
    destination_parent_key: null, destination_revision: '002', anchor_key: 'A', placement: 'after',
  })
  assert.equal(dropTreeMove(moveRows, pick('BT', 'BT2', 'BT3'), moveRows.get('B')!, 0.5), null)
  assert.equal(dropTreeMove(moveRows, pick('B', 'A', 'C'), moveRows.get('WS2')!, 0.5), null)
})
