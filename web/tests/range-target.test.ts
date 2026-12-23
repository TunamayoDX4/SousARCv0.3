import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { EditableBody, InlineNode, TextInlineNode } from '../src/reader/types.ts'
import { lineTarget, rangeFromOffsets, rangeOffsets, selectRange } from '../src/references/rangeTarget.ts'
import type { RangeTarget } from '../src/references/types.ts'

const key = (n: number) => Buffer.from([0, 0, 0, 0, 0, 0, 0, n]).toString('base64url')
const parent = key(1)
const document = '01900123-4567-7000-8000-000000000001'
const text = (n: number, value: string): TextInlineNode<true> => ({ type: 'text', key: key(n), text: value })

function paragraph(children: InlineNode<true>[]): EditableBody {
  return { schema_version: 13, 'doc-root': {
    type: 'section', anchor: key(0), heading: { level: 1, title: '本' },
    children: [{ type: 'paragraph', key: parent, children }],
  } }
}

function range(a: number, start: number, b: number, end: number): RangeTarget {
  return { kind: 'range', parent, start: { key: key(a), offset: start }, end: { key: key(b), offset: end } }
}

function roundTrip(body: EditableBody, from: number, to: number, target: RangeTarget) {
  assert.deepEqual(rangeFromOffsets(body, target.parent, from, to), target)
  assert.deepEqual(rangeOffsets(body, target), { from, to })
}

function reject(body: EditableBody, target: RangeTarget) {
  assert.equal(rangeOffsets(body, target), undefined)
  assert.equal(selectRange(body, target), undefined)
}

test('UTF-16 round trips through leaf-local graphemes and retains nested links and code', () => {
  const body = paragraph([
    { type: 'strong', key: key(2), children: [
      text(3, '外👩🏽‍🚀は\n'),
      { type: 'link', key: key(4), href: 'https://example.org', children: [
        { type: 'code', key: key(5), text: 'か\u3099外' },
      ] },
    ] },
    text(6, '右端'),
  ])
  const original = structuredClone(body)
  const target = range(3, 1, 5, 1)
  const end = '外👩🏽‍🚀は\nか\u3099'.length
  roundTrip(body, 1, end, target)
  assert.deepEqual(selectRange(body, target), {
    anchor: key(0),
    inlines: [{ type: 'strong', key: key(2), children: [
      text(3, '👩🏽‍🚀は\n'),
      { type: 'link', key: key(4), href: 'https://example.org', children: [
        { type: 'code', key: key(5), text: 'か\u3099' },
      ] },
    ] }],
  })
  roundTrip(body, end - 3, end - 2, range(3, 3, 3, 4))
  for (let i = 2; i < '外👩🏽‍🚀'.length; i++) {
    assert.equal(rangeFromOffsets(body, parent, 0, i), undefined)
    assert.equal(rangeFromOffsets(body, parent, i, end), undefined)
  }
  assert.equal(rangeFromOffsets(body, parent, 0, end - 1), undefined)
  assert.deepEqual(body, original)
})

test('a grapheme may span marks, but a saved or new endpoint cannot split it', () => {
  for (const [left, right] of [['か', '\u3099'], ['👩🏽\u200d', '🚀'], ['🇯', '🇵'], ['\r', '\n']]) {
    const body = paragraph([text(2, '前' + left), { type: 'italic', key: key(3), children: [
      { type: 'code', key: key(4), text: right + '後' },
    ] }])
    const between = 1 + left.length, end = between + right.length
    reject(body, range(2, 1, 2, 2))
    reject(body, range(4, 0, 4, 1))
    assert.equal(rangeFromOffsets(body, parent, 1, between), undefined)
    assert.equal(rangeFromOffsets(body, parent, between, end), undefined)
    roundTrip(body, 1, end, range(2, 1, 4, 1))
  }
})

test('ruby, inline image and authored reference count as single indivisible units', () => {
  const atoms: InlineNode<true>[] = [
    { type: 'ruby', key: key(2), reading: 'あおば', children: [text(3, '青葉')] },
    { type: 'inline_image', key: key(4), image_key: document, viewer_enabled: true, alt: '画像', element_description: '' },
    { type: 'inline_reference', key: key(5), ref: {
      kind: 'import', document, export_id: '01900123-4567-7000-8000-000000000002',
    } },
  ]
  const body = paragraph([text(6, '前'), ...atoms, text(7, '\u3099後')])
  roundTrip(body, 1, 4, range(2, 0, 5, 1))
  assert.deepEqual(selectRange(body, range(2, 0, 5, 1)), { inlines: atoms, anchor: key(0) })
  reject(body, range(3, 0, 3, 1))
  for (const [i, n] of [2, 4, 5].entries()) {
    roundTrip(body, i + 1, i + 2, range(n, 0, n, 1))
    reject(body, range(n, 0, n, 2))
  }
})

test('this line uses explicit breaks only and rejects empty lines and invalid carets', () => {
  const body = paragraph([text(2, '\n一行\n'), { type: 'small', key: key(3), children: [
    text(4, '二'), text(5, '行\n\n😀'),
  ] }])
  for (const at of [1, 2, 3]) assert.deepEqual(lineTarget(body, parent, at), range(2, 1, 2, 3))
  for (const at of [4, 5, 6]) assert.deepEqual(lineTarget(body, parent, at), range(4, 0, 5, 1))
  for (const at of [8, 10]) assert.deepEqual(lineTarget(body, parent, at), range(5, 3, 5, 4))
  for (const at of [-1, 0, 7, 9, 11, NaN, 1.5]) assert.equal(lineTarget(body, parent, at), undefined)
  assert.equal(lineTarget(paragraph([text(2, '末\n')]), parent, 2), undefined)
  assert.equal(lineTarget(paragraph([]), parent, 0), undefined)
})

test('this line stops at explicit CR, CRLF and Unicode separators across styled leaves', () => {
  const body = paragraph([text(2, '前\r'), { type: 'strong', key: key(3), children: [
    text(4, '中\r'), text(5, '\n後\u2028次\u2029末'),
  ] }])
  assert.deepEqual(lineTarget(body, parent, 1), range(2, 0, 2, 1))
  assert.deepEqual(lineTarget(body, parent, 2), range(4, 0, 4, 1))
  assert.equal(lineTarget(body, parent, 4), undefined)
  assert.deepEqual(lineTarget(body, parent, 5), range(5, 1, 5, 2))
  assert.deepEqual(lineTarget(body, parent, 7), range(5, 3, 5, 4))
  assert.deepEqual(lineTarget(body, parent, 10), range(5, 5, 5, 6))
})

test('only regular cells or paragraphs can be parents and the nearest section supplies the anchor', () => {
  const body = paragraph([text(2, '別段落')])
  body['doc-root'].children.push({
    type: 'section', anchor: key(4), heading: { title: '節', level: 2 }, children: [
      { type: 'list', key: key(5), ordered: false, children: [{ type: 'list_item', key: key(6), children: [
        { type: 'quote', key: key(7), children: [
          { type: 'table', header: { metadata: { key: key(8) }, settings: {} },
            body: { rows: [{ type: 'table_row', key: key(9), cols: [
              { type: 'table_cell', key: key(10), colspan: 2, children: [text(11, '一行\n二行')] },
              { type: 'dummy', count: 1 },
              { type: 'function_cell', key: key(12), formula: { language_version: 1, source: '1' } },
            ] }] } },
        ] },
      ] }] },
    ],
  })
  const target = { ...range(11, 3, 11, 5), parent: key(10) }
  roundTrip(body, 3, 5, target)
  assert.deepEqual(lineTarget(body, key(10), 3), target)
  assert.deepEqual(selectRange(body, target), { anchor: key(4), inlines: [text(11, '二行')] })
  reject(body, range(2, 0, 11, 1))
  for (const n of [0, 4, 8, 9, 12, 13]) {
    reject(body, { ...target, parent: key(n) })
    assert.equal(rangeFromOffsets(body, key(n), 0, 1), undefined)
  }
})

test('outside inserts remain outside, missing or ambiguous leaves and invalid offsets fail closed', () => {
  const selected = [text(2, '左'), text(3, ''), text(4, '右')]
  const target = range(2, 0, 4, 1)
  const body = paragraph([text(5, '前'), ...selected, text(6, '後')])
  roundTrip(paragraph(selected), 0, 2, target)
  roundTrip(body, 1, 3, target)
  assert.deepEqual(selectRange(body, target)?.inlines, [text(2, '左'), text(4, '右')])
  reject(paragraph([text(2, '左右')]), target)
  reject(paragraph([...selected, text(4, '重複')]), target)
  for (const [a, b] of [[-1, 2], [2, 1], [1, 1], [0.5, 1], [0, 5], [0, NaN]]) {
    assert.equal(rangeFromOffsets(body, parent, a, b), undefined)
  }
  for (const bad of [
    range(2, 0, 2, 0), range(4, 0, 2, 1), range(2, 1, 4, 1), range(2, 0, 4, 0),
    range(3, 0, 4, 1), range(2, -1, 4, 1), range(2, 0, 4, 0.5), range(2, 0, 4, 2),
  ]) reject(body, bad)
})

test('every nonempty slice within one leaf round trips at grapheme boundaries', () => {
  const units = ['前', '👩🏽‍🚀', 'は', 'か\u3099', '\n', '🇯🇵', '後']
  const body = paragraph([text(2, units.join(''))])
  const offsets = [0]
  for (const unit of units) offsets.push(offsets[offsets.length - 1] + unit.length)
  for (let i = 0; i < units.length; i++) for (let j = i + 1; j <= units.length; j++) {
    const target = range(2, i, 2, j)
    roundTrip(body, offsets[i], offsets[j], target)
    assert.deepEqual(selectRange(body, target)?.inlines, [text(2, units.slice(i, j).join(''))])
  }
})
