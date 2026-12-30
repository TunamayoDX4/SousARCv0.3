import { fileURLToPath } from 'node:url'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readdirSync, readFileSync } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { test } from 'node:test'
import type { SectionNode, TableCellHandle, TableNode, TableRow } from '../src/reader/types.ts'
import { needsSsdfV9Upgrade, upgradeSsdfV9 } from '../src/migration/ssdfV9.ts'

const key = (n: number) => {
  const bytes = Buffer.alloc(8)
  bytes.writeBigUInt64BE(BigInt(n))
  return bytes.toString('base64url')
}

interface LegacyNode {
  type: string
  key?: string
  anchor?: string
  children?: LegacyNode[]
}
interface LegacyTable {
  type: 'table'
  anchor: string
  caption: string
  children: { key: string; children: { key: string; children: unknown[] }[] }[]
}
interface LegacyBody {
  'doc-root': { children: LegacyNode[]; type: 'section' }
  metadata?: unknown
}
function fixture(name: 'legacy-v3' | 'merged-v8'): LegacyBody {
  const file = new URL('fixtures/ssdf-v9/' + name + '.json', import.meta.url)
  return JSON.parse(readFileSync(file, 'utf8'))
}

const body = (version: number, children: unknown[]) => ({
  schema_version: version, 'doc-root': { type: 'section', anchor: key(1), heading: { level: 1, title: '本文' }, children },
})
const table = (children: unknown[], header_position?: string) => ({
  type: 'table', anchor: key(2), children, ...(header_position !== undefined && { header_position }),
})
const row = (n: number, ...children: unknown[]) => ({ type: 'table_row', key: key(n), children })
const cell = (n: number, attrs: Record<string, unknown> = {}) => ({ type: 'table_cell', key: key(n), children: [], ...attrs })
const paragraph = (n: number, ...children: unknown[]) => ({ type: 'paragraph', key: key(n), children })
const text = (n: number, text: string) => ({ type: 'text', key: key(n), text })
const image = (n: number) => ({
  type: 'image', key: key(n), image_key: '018eeff1-39c3-7001-aaf2-03cd27945b02',
  viewer_enabled: false, alt: '画像', element_description: '説明\n2行目', thumbnail: { width: '100px', height: '40px' },
})
const inlineImage = (n: number) => ({ ...image(n), type: 'inline_image' })
const tableV9 = (...cells: unknown[]) => ({
  type: 'table', header: { metadata: { key: key(2), id: 'moon_1', display_name: '月', description: '観測用' }, settings: {} },
  body: { rows: [{ type: 'table_row', key: key(3), cols: cells }] },
})

function keys(value: unknown): string[] {
  if (Array.isArray(value)) return value.flatMap(keys)
  if (value === null || typeof value !== 'object') return []
  return Object.entries(value).flatMap(([name, value]) => name === 'key' || name === 'anchor' ? [String(value)] : keys(value))
}

function findTable(root: SectionNode<true>): TableNode<true>
function findTable(root: LegacyBody['doc-root']): LegacyTable
function findTable(root: LegacyNode): object {
  function visit(node: LegacyNode): LegacyNode | undefined {
    if (node.type === 'table') return node
    for (const child of node.children ?? []) {
      const found = visit(child)
      if (found) return found
    }
    return undefined
  }
  const found = visit(root)
  assert.ok(found, 'Expected a table in the fixture')
  return found
}

function realCell(cell: TableCellHandle<true>) {
  assert.ok(cell.type === 'table_cell')
  return cell
}

test('legacy padding, header inference, draft text, original keys and deterministic result', async () => {
  const input = fixture('legacy-v3')
  const before = structuredClone(input)
  const output = await upgradeSsdfV9(input)
  const oldTable = findTable(input['doc-root'])
  const converted = findTable(output['doc-root'])
  assert.equal(output.schema_version, 9)
  assert.deepEqual(input, before)
  assert.equal(output['doc-root'].heading.title, '')
  assert.deepEqual(converted.header, {
    metadata: { key: oldTable.anchor, display_name: '未確定\n' },
    settings: { header_position: 'first_row' },
  })
  assert.deepEqual(converted.body.rows.map(r => r.cols.length), [2, 2, 2])
  for (const [i, r] of oldTable.children.entries()) {
    assert.equal(r.key, converted.body.rows[i].key)
    for (const [j, c] of r.children.entries()) {
      const actual = realCell(converted.body.rows[i].cols[j])
      assert.equal(actual.key, c.key)
      assert.deepEqual(actual.children, c.children)
    }
  }
  assert.deepEqual(realCell(converted.body.rows[2].cols[0]).children, [])
  const afterKeys = keys(output)
  assert.equal(afterKeys.length, new Set(afterKeys).size)
  keys(input).forEach(k => assert.ok(afterKeys.includes(k)))
  assert.deepEqual(await upgradeSsdfV9(input), output)
  assert.deepEqual(await upgradeSsdfV9(output), output)
})

test('v1–v3 keep the old first-column inference, single-cell exception and width-zero rule', async () => {
  for (const version of [1, 2, 3]) {
    for (const [rows, expected] of [
      [[row(3, cell(4, { header: true }))], 'first_row'],
      [[row(3, cell(4, { header: true }), cell(5)), row(6, cell(7, { header: true }))], 'first_column'],
      [[row(3, cell(4), cell(5)), row(6)], undefined],
      [[row(3), row(4)], undefined],
      [[], undefined],
    ] as const) {
      const result = await upgradeSsdfV9(body(version, [table([...rows])]))
      const migrated = findTable(result['doc-root'])
      assert.equal(migrated.header.settings.header_position, expected)
      assert.deepEqual(await upgradeSsdfV9(result), result)
    }
  }
})

test('every old version upgrades even without tables, preserving the body and metadata', async () => {
  for (let version = 1; version <= 8; version++) {
    const input = body(version, [{ type: 'paragraph', key: key(2), children: [{ type: 'text', key: key(3), text: '本文' }] }])
    const withMetadata = version >= 5 ? { ...input, metadata: { links: [] } } : input
    assert.deepEqual(await upgradeSsdfV9(withMetadata), { ...withMetadata, schema_version: 9 })
  }
})

test('every old version keeps the inline arrays of populated and empty cells', async () => {
  for (let version = 1; version <= 8; version++) {
    const children = [text(6, '本文\n'), { type: 'emphasis', key: key(7), children: [text(8, '強調')] }]
    const input = body(version, [table([row(3, cell(4, { children }), cell(5))], version >= 4 ? 'none' : undefined)])
    const result = await upgradeSsdfV9(input)
    const cells = findTable(result['doc-root']).body.rows[0].cols
    assert.deepEqual(cells, [cell(4, { children }), cell(5)])
    assert.equal(needsSsdfV9Upgrade(result), false)
    assert.deepEqual(await upgradeSsdfV9(result), result)
  }
})

test('large merged rectangles retain compressed coverage and enforce span area', async () => {
  const rows = [row(3, cell(4, { rowspan: 65, colspan: 1000 })),
    ...Array.from({ length: 64 }, (_, i) => row(5 + i))]
  const output = await upgradeSsdfV9(body(4, [table(rows, 'none')]))
  const migrated = findTable(output['doc-root'])
  assert.equal(migrated.body.rows.length, 65)
  assert.deepEqual(migrated.body.rows[0].cols[1], { type: 'dummy', count: 999 })
  assert.ok(migrated.body.rows.slice(1).every(r => r.cols.length === 1 && r.cols[0].type === 'dummy' && r.cols[0].count === 1000))
  assert.deepEqual(await upgradeSsdfV9(output), output)
  rows[0] = row(3, cell(4, { rowspan: 66, colspan: 1000 }))
  rows.push(row(123))
  await assert.rejects(upgradeSsdfV9(body(4, [table(rows, 'none')])), /span exceeds/)
})

test('v8 merged cells under closed ancestors produce canonical dummy runs', async () => {
  const input = fixture('merged-v8')
  const result = await upgradeSsdfV9(input)
  const oldTable = findTable(input['doc-root'])
  const migrated = findTable(result['doc-root'])
  assert.deepEqual(migrated.header, { metadata: { key: oldTable.anchor, display_name: oldTable.caption }, settings: {} })
  assert.deepEqual(migrated.body.rows.map(r => r.cols.map(c => c.type === 'dummy' ? c.count : c.key)), [
    [oldTable.children[0].children[0].key, 1, oldTable.children[0].children[1].key, 1],
    [4],
    [oldTable.children[2].children[0].key, 1, oldTable.children[2].children[1].key, 1],
  ])
  assert.deepEqual(realCell(migrated.body.rows[0].cols[0]).children, oldTable.children[0].children[0].children)
  assert.equal(realCell(migrated.body.rows[2].cols[0]).rowspan, undefined)
  assert.deepEqual(result.metadata, input.metadata)
  assert.deepEqual(result['doc-root'].children.slice(1), input['doc-root'].children.slice(1))
  keys(input).forEach(k => assert.ok(keys(result).includes(k)))
  assert.equal(keys(result).length, new Set(keys(result)).size)
  assert.deepEqual(await upgradeSsdfV9(result), result)
})

test('legacy padding keys avoid collisions anywhere in the original body, including later nodes', async () => {
  const paddingKey = (attempt: number) => {
    const bytes = Buffer.alloc(16)
    bytes.writeBigUInt64BE(1n)
    bytes.writeBigUInt64BE(BigInt(attempt), 8)
    return createHash('sha256').update('sousarc-ssdf-table-padding-v4\0')
      .update(Buffer.from(key(6), 'base64url')).update(bytes).digest().subarray(0, 8).toString('base64url')
  }
  const input = body(1, [
    table([row(3, cell(4), cell(5)), row(6, cell(7))]),
    { type: 'paragraph', key: paddingKey(0), children: [text(8, 'Keep')] },
  ])
  const result = await upgradeSsdfV9(input)
  const migrated = findTable(result['doc-root'])
  const padding = realCell(migrated.body.rows[1].cols[1])
  assert.equal(padding.key, paddingKey(1))
  assert.deepEqual(padding.children, [])
  assert.deepEqual(result['doc-root'].children[1], input['doc-root'].children[1])
  assert.equal(keys(result).length, new Set(keys(result)).size)
})

test('reject old invalid grids, missing and conflicting keys, unsupported versions and node shapes', async () => {
  const invalid = [
    body(4, [table([row(3, cell(4)), row(5)], 'none')]),
    body(4, [table([row(3, cell(4)), row(5, cell(6), cell(7))], 'none')]),
    body(4, [table([row(3, cell(4, { rowspan: 2 }))], 'none')]),
    body(4, [table([row(3, cell(4), cell(5, { rowspan: 2 }), cell(6)), row(7, cell(8, { colspan: 2 }))], 'none')]),
    body(4, [table([row(3, cell(4, { colspan: 2 }))], 'first_column')]),
    body(4, [table([row(3, cell(4, { rowspan: 2 })), row(5)], 'first_row')]),
    body(4, [table([row(3, cell(4, { colspan: 0 }))], 'none')]),
    body(4, [table([row(3, cell(4, { colspan: 1001 }))], 'none')]),
    body(4, [table([row(3, cell(4, { colspan: 1.5 }))], 'none')]),
    body(4, [table([row(3, cell(4, { header: true }))], 'none')]),
    body(4, [table([row(3, cell(4))])]),
    body(3, [table([row(3, cell(4, { colspan: 1 }))])]),
    body(1, [table([row(3, cell(2))])]),
    body(1, [table([row(3, { type: 'table_cell', children: [] })])]),
    body(1, [table([row(3, cell(4, { key: 'AAAAAAAAAAB' }))])]),
    body(1, [table([row(3, cell(4, { key: key(4) + '\n' }))])]),
    body(1, [{ type: 'paragraph', key: key(3), children: [{ type: 'link', key: key(4), href: '', children: [] }] }]),
    body(10, []),
    body(13, []),
    null,
    [],
  ]
  for (const input of invalid) {
    const copy = structuredClone(input)
    await assert.rejects(upgradeSsdfV9(input))
    assert.deepEqual(input, copy)
  }
})

test('v9 rejects absent, excess, split or misplaced dummies and invalid cell children', async () => {
  const valid = await upgradeSsdfV9(fixture('merged-v8'))
  // Only malformed wire inputs add fields or children outside the typed v9 model.
  const alterations: Array<(rows: TableRow<true>[]) => void> = [
    rows => rows[0].cols.splice(1, 1),
    rows => {
      const dummy = rows[1].cols[0]
      assert.ok(dummy.type === 'dummy')
      dummy.count++
    },
    rows => rows[1].cols.splice(0, 1, { type: 'dummy', count: 2 }, { type: 'dummy', count: 2 }),
    rows => rows[2].cols.reverse(),
    rows => Object.assign(rows[1].cols[0], { key: key(123) }),
    rows => Object.assign(realCell(rows[0].cols[0]), { children: [paragraph(123, text(124, '旧')), text(125, '新')] }),
    rows => Object.assign(realCell(rows[0].cols[0]), { children: [{ type: 'quote', key: key(123), children: [] }] }),
  ]
  for (const alter of alterations) {
    const input = structuredClone(valid)
    alter(findTable(input['doc-root']).body.rows)
    await assert.rejects(upgradeSsdfV9(input))
  }
  const imageOnly = structuredClone(valid)
  const [image] = imageOnly['doc-root'].children.splice(1, 1)
  assert.ok(image.type === 'image')
  Object.assign(realCell(findTable(imageOnly['doc-root']).body.rows[0].cols[0]), { children: [image] })
  const converted = await upgradeSsdfV9(imageOnly)
  assert.deepEqual(realCell(findTable(converted['doc-root']).body.rows[0].cols[0]).children, [{ ...image, type: 'inline_image' }])
  assert.deepEqual(await upgradeSsdfV9(converted), converted)
})

test('same-version detection looks at direct real cell children throughout the document', () => {
  assert.equal(needsSsdfV9Upgrade(null), false)
  assert.equal(needsSsdfV9Upgrade(undefined), false)
  for (let version = 1; version <= 8; version++) assert.equal(needsSsdfV9Upgrade(body(version, [])), true)
  assert.equal(needsSsdfV9Upgrade(body(10, [])), false)
  assert.equal(needsSsdfV9Upgrade(body(11, [])), false)
  assert.equal(needsSsdfV9Upgrade(body(12, [])), false)
  assert.equal(needsSsdfV9Upgrade(body(13, [])), false)
  assert.equal(needsSsdfV9Upgrade(body(14, [])), false)
  assert.equal(needsSsdfV9Upgrade(body(15, [])), false)
  assert.equal(needsSsdfV9Upgrade(body(16, [])), true)
  assert.equal(needsSsdfV9Upgrade({}), true)
  assert.equal(needsSsdfV9Upgrade(body(9, [paragraph(4, inlineImage(5)), image(6)])), false)
  assert.equal(needsSsdfV9Upgrade(body(9, [tableV9(cell(4), cell(5, { children: [inlineImage(6)] }))])), false)
  for (const child of [paragraph(10), image(10)]) {
    const old = body(9, [{
      type: 'collapse', key: key(7), default_close: true, children: [{
        type: 'list', key: key(8), ordered: true, children: [{
          type: 'list_item', key: key(9), children: [tableV9(cell(4), cell(5, { children: [child] }))],
        }],
      }],
    }])
    assert.equal(needsSsdfV9Upgrade(old), true)
  }
})

test('experimental v9 cells flatten only their blocks and preserve all line boundaries and image settings', async () => {
  const strong = { type: 'strong', key: key(11), children: [text(12, '太字\n本文')] }
  const originalTable = tableV9(
    cell(4, { children: [paragraph(10), paragraph(13, strong), image(14), paragraph(15), paragraph(16)] }),
    cell(5, { children: [paragraph(17)] }),
    cell(6, { children: [image(18)] }),
    cell(7, { children: [text(19, '新形式'), inlineImage(20)] }),
    cell(8),
  )
  const old = body(9, [
    originalTable,
    paragraph(21, text(22, '表外'), inlineImage(23)), image(24),
  ])
  const before = structuredClone(old)
  const converted = await upgradeSsdfV9(old)
  const cells = findTable(converted['doc-root']).body.rows[0].cols.map(realCell)
  assert.deepEqual(cells[0].children.map(child => child.type), [
    'text', 'strong', 'text', 'inline_image', 'text', 'text',
  ])
  for (const index of [0, 2, 4, 5]) {
    assert.deepEqual(cells[0].children[index], { type: 'text', key: cells[0].children[index].key, text: '\n' })
  }
  assert.deepEqual(cells[0].children[1], strong)
  assert.deepEqual(cells[0].children[3], inlineImage(14))
  assert.deepEqual(cells[1].children, [])
  assert.deepEqual(cells[2].children, [inlineImage(18)])
  assert.deepEqual(cells[3].children, [text(19, '新形式'), inlineImage(20)])
  assert.deepEqual(cells[4].children, [])
  assert.deepEqual(findTable(converted['doc-root']).header, originalTable.header)
  assert.deepEqual(converted['doc-root'].children.slice(1), old['doc-root'].children.slice(1))
  const removed = [10, 13, 15, 16, 17].map(key)
  const convertedKeys = keys(converted)
  assert.equal(convertedKeys.length, new Set(convertedKeys).size)
  for (const original of keys(old)) assert.equal(convertedKeys.includes(original), !removed.includes(original))
  assert.deepEqual(old, before)
  assert.equal(needsSsdfV9Upgrade(old), true)
  assert.equal(needsSsdfV9Upgrade(converted), false)
  assert.deepEqual(await upgradeSsdfV9(old), converted)
  assert.deepEqual(await upgradeSsdfV9(converted), converted)
})

test('experimental v9 line break keys are deterministic and avoid later and removed keys', async () => {
  function lfKey(attempt: number) {
    const bytes = Buffer.alloc(16)
    bytes.writeBigUInt64BE(1n)
    bytes.writeBigUInt64BE(BigInt(attempt), 8)
    return createHash('sha256').update('sousarc-ssdf-table-lf-v9\0')
      .update(Buffer.from(key(4), 'base64url')).update(bytes).digest().subarray(0, 8).toString('base64url')
  }
  const old = body(9, [
    tableV9(cell(4, { children: [{ ...paragraph(5), key: lfKey(0) }, paragraph(6)] })),
    { ...paragraph(7), key: lfKey(1) },
  ])
  const converted = await upgradeSsdfV9(old)
  assert.deepEqual(realCell(findTable(converted['doc-root']).body.rows[0].cols[0]).children, [
    { type: 'text', key: lfKey(2), text: '\n' },
  ])
  assert.deepEqual(await upgradeSsdfV9(old), converted)
  assert.deepEqual(await upgradeSsdfV9(converted), converted)
})

test('migration rejects legacy mixtures, unknown nodes and invalid inline image placements or fields', async () => {
  const invalidCells = [
    [paragraph(5), text(6, '混在')],
    [inlineImage(5), image(6)],
    [paragraph(5, inlineImage(6))],
    [paragraph(5), { type: 'unknown', key: key(6) }],
    [{ type: 'unknown', key: key(5) }],
    [{ ...inlineImage(5), image_key: 'invalid' }],
    [{ ...inlineImage(5), thumbnail: {} }],
    [{ ...inlineImage(5), viewer_enabled: 'true' }],
    [{ ...inlineImage(5), alt: undefined }],
  ]
  const invalid = [
    ...invalidCells.map(children => body(9, [tableV9(cell(4, { children }))])),
    body(8, [paragraph(5, inlineImage(6))]),
    body(8, [table([row(3, cell(4, { children: [inlineImage(5)] }))], 'none')]),
    body(9, [inlineImage(5)]),
    body(9, [paragraph(5, image(6))]),
    ...[
      ...['strong', 'emphasis', 'italic', 'small', 'strike'].map(type => ({ type })),
      { type: 'link', href: 'https://example.com' },
      { type: 'ruby', reading: 'よみ' },
      { type: 'text_color', color: '#123456' },
      { type: 'background_color', color: '#123456' },
    ].flatMap(format => {
      const wrapped = { ...format, key: key(5), children: [inlineImage(6)] }
      return [body(9, [paragraph(7, wrapped)]), body(9, [tableV9(cell(4, { children: [wrapped] }))])]
    }),
    body(9, [tableV9(cell(4, { children: [paragraph(5), paragraph(5)] }))]),
  ]
  for (const input of invalid) {
    const before = structuredClone(input)
    await assert.rejects(upgradeSsdfV9(input))
    assert.deepEqual(input, before)
  }
})

test('legacy padding limit prevents disproportionate expansion', async () => {
  const cells = Array.from({ length: 257 }, (_, i) => cell(1000 + i))
  const rows = [row(3, ...cells), ...Array.from({ length: 256 }, (_, i) => row(4 + i))]
  await assert.rejects(upgradeSsdfV9(body(1, [table(rows)])), /padding exceeds/)
})

test('seed templates are the seven original bodies converted to v9 with keys omitted', async () => {
  const originals = new URL('../../src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/documents/', import.meta.url)
  const templates = new URL('../../tests/ssdf-v9/documents/', import.meta.url)
  const files = readdirSync(originals)
  assert.equal(files.length, 7)
  assert.deepEqual(readdirSync(templates), files)
  for (const file of files) {
    const input = JSON.parse(readFileSync(new URL(file, originals), 'utf8'))
    let counter = 0
    function assign(node: LegacyNode) {
      node[node.type === 'section' || node.type === 'table' ? 'anchor' : 'key'] = key(counter++)
      node.children?.forEach(assign)
    }
    assign(input['doc-root'])
    const result = await upgradeSsdfV9(input)
    assert.equal(needsSsdfV9Upgrade(result), false)
    assert.deepEqual(await upgradeSsdfV9(result), result)
    const withoutKeys = JSON.parse(JSON.stringify(result, (name, value) => ['key', 'anchor'].includes(name) ? undefined : value))
    assert.deepEqual(JSON.parse(readFileSync(new URL(file, templates), 'utf8')), withoutKeys)
  }
})

test('stdin CLI emits only converted JSON and reports malformed input without leaking document text', async () => {
  const script = new URL('../../scripts/upgrade-ssdf-v9.ts', import.meta.url)
  const input = fixture('merged-v8')
  const run = (input: string) => spawnSync(process.execPath, [fileURLToPath(script)], { input, encoding: 'utf8' })
  const good = run(JSON.stringify(input))
  assert.equal(good.status, 0)
  assert.equal(good.stderr === '', true)
  assert.deepEqual(JSON.parse(good.stdout), await upgradeSsdfV9(input))
  const bad = run('{"secret":"SECRET_PERSONAL_CONTENT"} trailing')
  assert.equal(bad.status, 1)
  assert.equal(bad.stdout === '', true)
  assert.equal(bad.stderr === 'SSDF v9 conversion failed\n', true)
})
