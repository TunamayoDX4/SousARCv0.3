import assert from 'node:assert/strict'
import { test } from 'node:test'
import { gridAreaLabel, gridCoordinates, inlineTarget, pickerGrid, rangeParents, rangePickerText, usableRangeBasis } from '../src/editor/referencePickerModel.ts'
import { targetBlocks, targetIndex } from '../src/editor/referenceTargets.ts'
import type { EditableBody, InlineNode, TableNode, TextInlineNode } from '../src/reader/types.ts'
import { cellTarget, rectTarget, rowTarget } from '../src/references/gridTarget.ts'
import { rangeFromOffsets, selectRange } from '../src/references/rangeTarget.ts'

const key = (n: number) => Buffer.from([0, 0, 0, 0, 0, 0, 0, n]).toString('base64url')
const document = '01900123-4567-7000-8000-000000000001'
const text = (n: number, value: string): TextInlineNode<true> => ({ type: 'text', key: key(n), text: value })

function body(children: EditableBody['doc-root']['children']): EditableBody {
  return { schema_version: 13, 'doc-root': { type: 'section', anchor: key(0), heading: { level: 1, title: '本' }, children } }
}

test('readable source maps only whole graphemes, ruby, image and reference to authored offsets', () => {
  const emoji = '👩🏽‍🚀'
  const ruby: InlineNode<true> = { type: 'ruby', key: key(5), reading: 'あおば', children: [text(6, '青葉')] }
  const image: InlineNode<true> = { type: 'inline_image', key: key(7), image_key: document, alt: '図', viewer_enabled: true, element_description: '' }
  const ref: InlineNode<true> = { type: 'inline_reference', key: key(8), ref: { kind: 'import', document, export_id: document } }
  const children = [text(2, '前か'), { type: 'strong' as const, key: key(3), children: [text(4, '\u3099' + emoji)] },
    ruby, image, ref, text(9, '\n後')]
  const source = body([{ type: 'paragraph', key: key(1), children }])
  const picker = rangePickerText(children)
  const start = picker.display.indexOf('か'), end = picker.display.indexOf('\n')
  assert.equal(picker.display, '前か\u3099' + emoji + '［青葉（あおば）］［画像 図］［参照］\n後')
  assert.equal(picker.toSource(start + 1), undefined)
  assert.equal(picker.toSource(picker.display.indexOf(emoji) + 1), undefined)
  for (const part of ['青葉', '図', '参照']) assert.equal(picker.toSource(picker.display.indexOf(part)), undefined)
  const from = picker.toSource(start)!, to = picker.toSource(end)!
  const target = rangeFromOffsets(source, key(1), from, to)!
  assert.deepEqual(target.start, { key: key(2), offset: 1 })
  assert.deepEqual(target.end, { key: key(8), offset: 1 })
  assert.deepEqual(selectRange(source, target)?.inlines, [text(2, 'か'), ...children.slice(1, -1)])
  assert.equal(picker.toDisplay(from), start)
  assert.equal(picker.toDisplay(to), end)
})

test('textarea newline normalization keeps CRLF atomic even across styled leaves', () => {
  const children = [text(2, '前\r'), { type: 'strong' as const, key: key(3), children: [text(4, '\n後')] }]
  const picker = rangePickerText(children)
  assert.equal(picker.display, '前\n後')
  assert.equal(picker.toSource(1), 1)
  assert.equal(picker.toSource(2), 3)
  assert.equal(picker.toDisplay(2), undefined)
})

const one = { type: 'table_cell' as const, key: key(4), children: [text(5, '実セル')], rowspan: 2 }
const formula = { type: 'function_cell' as const, key: key(6), formula: { language_version: 1 as const, source: '1' } }
const table: TableNode<true> = {
  type: 'table', header: { metadata: { key: key(1), display_name: '一覧' }, settings: {} },
  body: { rows: [
    { type: 'table_row', key: key(2), cols: [one, formula] },
    { type: 'table_row', key: key(3), cols: [{ type: 'dummy', count: 1 }, { type: 'table_cell', key: key(7), children: [] }] },
  ] },
}

test('range parents include ordinary owner cells and nested paragraphs, excluding formulas and dummy cells', () => {
  const paragraph = { type: 'paragraph' as const, key: key(9), children: [text(10, '草稿')] }
  const index = targetIndex(body([table, { type: 'quote', key: key(8), children: [paragraph] }]))
  const parents = rangeParents(index)
  assert.deepEqual([...parents.keys()], [one.key, key(7), paragraph.key])
  assert.equal(parents.get(one.key)?.children, one.children)
  assert.match(parents.get(one.key)!.label, /1行 1列.*実セル/)
  assert.ok(!parents.has(formula.key))
})

test('picker recovers owner and expanded row/rectangle coordinates, preserving distinct insertion forms', () => {
  const grid = pickerGrid(table)!
  const index = targetIndex(body([table]))
  const cell = cellTarget(table, 1, 0)!
  const rect = rectTarget(table, { top: 1, left: 0, bottom: 1, right: 0 })!
  const row = rowTarget(table, 1)!
  assert.equal(cell.key, one.key)
  for (const item of [rect, row]) {
    assert.equal(item.expanded, true)
    assert.deepEqual(gridCoordinates(table, grid, item.target), item.area)
    assert.ok(targetBlocks(index, item.target))
    assert.equal(inlineTarget(item.target), false)
  }
  assert.equal(gridAreaLabel(row.area), '1〜2行、1〜2列')
  assert.deepEqual(gridCoordinates(table, grid, cell), rect.area)
  assert.equal(inlineTarget(cell), true)
})

test('an old range basis is never replaced by the latest basis without explicit choice', () => {
  const old = 'a'.repeat(64), latest = 'b'.repeat(64)
  assert.equal(usableRangeBasis(old, old, false), old)
  assert.equal(usableRangeBasis(latest, old, false), undefined)
  assert.equal(usableRangeBasis(latest, undefined, false), undefined)
  assert.equal(usableRangeBasis(latest, old, true), latest)
  assert.equal(usableRangeBasis('new', old, true), undefined)
  assert.equal(usableRangeBasis(undefined, old, true), undefined)
})
