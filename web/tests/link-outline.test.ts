import assert from 'node:assert/strict'
import { test } from 'node:test'
import { linkOutlineHeadings, linkOutlineRows } from '../src/editor/linkOutlineTree.ts'
import type { BlockNode, DocumentBody, HeadingLevel, SectionNode } from '../src/reader/types.ts'

const root = 'AAAAAAAAAAA'
const first = 'BBBBBBBBBBA'
const nested = 'CCCCCCCCCCA'
const deep = 'DDDDDDDDDDA'
const second = 'EEEEEEEEEEA'
const sibling = 'FFFFFFFFFFA'
const table = 'GGGGGGGGGGA'

function section(anchor: string, level: HeadingLevel, title: string, ...children: BlockNode[]): SectionNode {
  return { type: 'section', anchor, heading: { level, title }, children }
}

const body: DocumentBody = {
  schema_version: 9,
  'doc-root': section(root, 1, '本文',
    section(first, 2, '手順', section(nested, 4, '準備', section(deep, 6, 'Ａｌｐｈａ の設定'))),
    { type: 'table', header: { metadata: { key: table, display_name: 'Alpha 一覧' }, settings: {} }, body: { rows: [] } },
    { type: 'quote', children: [{ type: 'list', ordered: false, children: [{ type: 'list_item', children: [
      section(second, 2, '手順', section(sibling, 3, 'Alpha の確認')),
    ] }] }] }),
}
const headings = linkOutlineHeadings(body)
const expanded = new Set<string>()

test('includes the H1 root and nested sections in SSDF order while skipping tables', () => {
  const rows = linkOutlineRows(headings, '', expanded)
  assert.deepEqual(rows.map(row => [row.anchor, row.level, row.depth, row.parent, row.expanded]), [
    [root, 1, 1, null, true],
    [first, 2, 2, root, true],
    [nested, 4, 3, first, true],
    [deep, 6, 4, nested, undefined],
    [second, 2, 2, root, true],
    [sibling, 3, 3, second, undefined],
  ])
  assert.deepEqual(rows.filter(row => row.title === '手順').map(row => [row.anchor, row.position, row.size]), [
    [first, 1, 2], [second, 2, 2],
  ])
  assert.deepEqual(linkOutlineHeadings(null), [])
})

test('collapsing one heading preserves the subtree with the same title', () => {
  const rows = linkOutlineRows(headings, '', new Set([first]))
  assert.deepEqual(rows.map(row => row.anchor), [root, first, second, sibling])
  assert.equal(rows[1].expanded, false)
  assert.equal(rows[2].expanded, true)
})

test('filtering matches heading titles and retains their ancestors in order', () => {
  const rows = linkOutlineRows(headings, '  aLpHa  ', expanded)
  assert.deepEqual(rows.filter(row => row.matched).map(row => row.anchor), [deep, sibling])
  assert.deepEqual(rows.filter(row => row.expanded).map(row => row.anchor), [root, first, nested, second])
  assert.deepEqual(linkOutlineRows(headings, '設定', expanded).map(row => row.anchor), [root, first, nested, deep])
  assert.deepEqual(linkOutlineRows(headings, 'Alpha 一覧', expanded), [])
})

test('search expansion leaves the normal outline collapse state intact', () => {
  const browseCollapsed = new Set([first])
  const browse = linkOutlineRows(headings, '', browseCollapsed)
  assert.equal(linkOutlineRows(headings, '設定', expanded).at(-1)?.anchor, deep)
  assert.deepEqual(linkOutlineRows(headings, '設定', new Set([nested])).map(row => row.anchor), [root, first, nested])
  assert.deepEqual(linkOutlineRows(headings, '　', browseCollapsed), browse)
})
