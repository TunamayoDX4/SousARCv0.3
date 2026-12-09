import assert from 'node:assert/strict'
import test from 'node:test'
import { defaultCollectionDefinitions, readCollectionDefinition } from '../src/reader/collectionConfig.ts'
import { collectionDropPosition, collectionMove, collectionOrder, keyboardCollectionMove, sortCollection } from '../src/reader/collectionOrder.ts'
import type { CollectionItem, CollectionResponse } from '../src/reader/collectionTypes.ts'
import type { Entry } from '../src/reader/types.ts'
import fixture from './fixtures/document-collection.json' with { type: 'json' }

const collection = fixture as CollectionResponse

function item(key: string, title: string, attributes: Partial<Entry> = {}): CollectionItem {
  const example = collection.items[0]
  return { ...example, entry: { ...example.entry, key, title, ...attributes } }
}

test('組み込み定義はレイアウトごとの標準項目と操作を指定する', () => {
  assert.deepEqual(defaultCollectionDefinitions, {
    list: { fields: ['kind', 'title', 'id', 'summary', 'tags'], actions: ['open', 'reorder'] },
    small: { fields: ['title', 'kind', 'id', 'path', 'summary', 'tags', 'overview'], actions: ['open', 'reorder'] },
    large: { fields: ['title', 'kind', 'id', 'path', 'summary', 'tags', 'overview', 'snippet'], actions: ['open', 'open-body', 'reorder'] },
  })
})

test('独自の定義の表示順を保ち、重複と未知の値を拒否する', () => {
  const definition = { fields: ['tags', 'title'], actions: ['open-body'] }
  assert.deepEqual(readCollectionDefinition(definition), definition)
  for (const invalid of [
    null, {}, { ...definition, fields: 'title' }, { ...definition, fields: ['title', 'title'] },
    { ...definition, fields: ['other'] }, { ...definition, actions: ['other'] },
    { ...definition, actions: ['open', 'open'] },
  ]) assert.throws(() => readCollectionDefinition(invalid), /collection/)
})

test('名前順は数値に対応し、同値なら昇順と降順のどちらでも本棚順を保つ', () => {
  const items = [item('first', '資料10'), item('second', '資料02'), item('third', '資料2'), item('fourth', '資料1')]
  const keys = (values: readonly CollectionItem[]) => values.map(({ entry }) => entry.key)
  assert.equal(sortCollection(items, 'manual'), items)
  assert.deepEqual(keys(sortCollection(items, 'name-asc')), ['fourth', 'second', 'third', 'first'])
  assert.deepEqual(keys(sortCollection(items, 'name-desc')), ['first', 'second', 'third', 'fourth'])
  assert.deepEqual(keys(items), ['first', 'second', 'third', 'fourth'])
})

test('並べ替えは同種の実際の兄弟に限り、位置が変わらない場合は送信しない', () => {
  const items = [
    item('a', '資料1'),
    item('other-parent', '別の親', { parent: 'parent' }),
    item('b', '資料2'),
    item('other-workshop', '別のWorkShop', { workshop: 'workshop' }),
    item('tag-a', 'BookのタグA', { kind: 'tag', scope: 'book' }),
    item('tag-b', 'BookのタグB', { kind: 'tag', scope: 'book' }),
    item('tag-workshop', 'WorkShopのタグ', { kind: 'tag', scope: 'workshop', parent: null }),
    item('c', '資料3'),
  ]
  const rows = collectionOrder({ items, order_revision: '0', tag_order_revision: 'tag-revision' })
  assert.deepEqual(keyboardCollectionMove(rows, 'a', false), {
    source_key: 'a', anchor_key: 'b', placement: 'after', base_revision: '0',
  })
  assert.deepEqual(keyboardCollectionMove(rows, 'tag-b', true), {
    source_key: 'tag-b', anchor_key: 'tag-a', placement: 'before', base_revision: 'tag-revision',
  })
  assert.deepEqual(collectionMove(rows, 'a', 'c', 'before'), {
    source_key: 'a', anchor_key: 'c', placement: 'before', base_revision: '0',
  })
  for (const target of ['a', 'b', 'other-parent', 'other-workshop', 'tag-a', 'tag-workshop', 'missing']) {
    assert.equal(collectionMove(rows, 'a', target, 'before'), null)
  }
  assert.equal(collectionMove(rows, 'b', 'a', 'after'), null)
  assert.equal(keyboardCollectionMove(rows, 'a', true), null)
  assert.equal(keyboardCollectionMove(rows, 'c', false), null)
  assert.equal(keyboardCollectionMove(rows, 'tag-a', true), null)
  assert.equal(collectionOrder({ items, order_revision: '0' }).has('tag-a'), false)
})

test('縦並びの行と横並びのカードで、ポインター位置を前後に変換する', () => {
  const rect = { left: 100, top: 100, width: 300, height: 80 }
  assert.equal(collectionDropPosition(rect, 400, 110, false, false), 'before')
  assert.equal(collectionDropPosition(rect, 150, 170, false, false), 'after')
  assert.equal(collectionDropPosition(rect, 110, 170, true, false), 'before')
  assert.equal(collectionDropPosition(rect, 380, 110, true, false), 'after')
  assert.equal(collectionDropPosition(rect, 380, 110, true, true), 'before')
})
