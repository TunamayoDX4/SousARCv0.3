const assert = require('node:assert/strict')
const { readdirSync, readFileSync } = require('node:fs')
const { createHash } = require('node:crypto')
const { join } = require('node:path')

const scratch = process.argv[2]
const { analyze_overview, decode, encode_write, summary_units, upgrade_table_body } = require(join(scratch, 'bindings/sousarc_ssdf.js'))
const fixtures = join(scratch, 'fixtures')
const wire = (name) => readFileSync(join(fixtures, `${name}.msgpack`))
const expected = (name) => JSON.parse(readFileSync(join(fixtures, `${name}.json`), 'utf8'))

assert.equal(summary_units('ｶﾞ👨‍👩‍👧‍👦e\u0301\r\n'), 5)
assert.deepStrictEqual(analyze_overview('# ああああ\n\n![森の地図](map.png)\n\n[精霊][ref]\n\n[ref]: https://example.org'), {
  html: '<h1>ああああ</h1>\n<p>森の地図</p>\n<p><a href="https://example.org">精霊</a></p>\n',
  text: 'ああああ\n森の地図\n精霊',
  blocks: ['ああああ', '森の地図', '精霊'],
  units: 20,
})
assert.deepStrictEqual(analyze_overview(''), { html: '', text: '', blocks: [], units: 0 })
assert.equal(analyze_overview('[森](https://example.org/' + 'a'.repeat(300_000) + ')').units, 2)
assert.throws(() => analyze_overview(' '.repeat(1024 * 1024 + 1)), { name: 'Error', message: /1 MiB/ })

const metadata = ['workshops', 'tree', 'entries', 'hits', 'documentHeader', 'saveReceipt', 'collection']
for (const kind of metadata) {
  assert.deepStrictEqual(decode(kind, wire(kind)), expected(kind))
}
assert.deepStrictEqual(decode('entries', Uint8Array.of(0x90)), [])
assert.deepStrictEqual(decode('collection', wire('writes/collection-basic')), expected('writes/collection-basic'))
assert.throws(() => decode('collection', Uint8Array.of(0x90)), /expected a MessagePack map/)
assert.throws(() => decode('collection', Buffer.from('81a56974656d739190', 'hex')), /expected a MessagePack map in array/)
assert.throws(() => decode('unknown', wire('tree')), /unknown SSDF decode kind/)
assert.throws(() => decode('tree', wire('workshops')), /expected a MessagePack map/)
assert.throws(() => decode('workshops', wire('tree')), /expected a MessagePack array/)
assert.throws(() => decode('tree', Uint8Array.of(0x81, 0, 0xc0)), /expected a valid MessagePack string/)
assert.throws(() => decode('workshops', Uint8Array.of(0x91, 0x90)), /expected a MessagePack map in array/)
assert.throws(() => decode('document', Buffer.concat([wire('sprites-money'), Uint8Array.of(0xc0)])), /trailing MessagePack data/)
assert.throws(() => decode('document', wire('sprites-money').subarray(0, -1)))

function takeAnchors(node, seen) {
  if (node.type === 'section' || node.type === 'table') {
    assert.match(node.anchor, /^[A-Za-z0-9_-]{11}$/)
    assert.equal(Buffer.from(node.anchor, 'base64url').byteLength, 8)
    assert.ok(!seen.has(node.anchor))
    seen.add(node.anchor)
    delete node.anchor
  }
  node.children?.forEach((child) => takeAnchors(child, seen))
}

const anchors = new Set()
let documents = 0
for (const file of readdirSync(fixtures)) {
  if (!file.endsWith('.msgpack')) continue
  const name = file.slice(0, -'.msgpack'.length)
  if (metadata.includes(name)) continue
  const document = decode('document', wire(name))
  takeAnchors(document['doc-root'], anchors)
  assert.deepStrictEqual(document, expected(name))
  const editing = decode('editSnapshot', wire(`edit/${name}`))
  assert.deepStrictEqual(editing, expected(`edit/${name}`))
  assert.deepStrictEqual(Buffer.from(encode_write('update', {
    request_id: '01a1cdde-1b0b-7fde-8102-7cfcf0df912f', base_revision: editing.revision, body: editing.body,
  })), readFileSync(join(fixtures, 'edit', name + '.update')))
  documents++
}
assert.equal(documents, 7)

const money = decode('document', wire('sprites-money'))
const section = money['doc-root'].children[1]
assert.equal(section.anchor, decode('hits', wire('hits'))[0].anchor)
assert.equal(section.children[1].anchor, '7v3sb6c6rds')

for (const name of ['snapshot', 'empty-snapshot', 'boundary-snapshot', 'tagged-snapshot', 'empty-tags-snapshot']) {
  assert.deepStrictEqual(decode('editSnapshot', wire('writes/' + name)), expected('writes/' + name))
}
const rendered = decode('document', wire('writes/body'))
const [paragraph, block] = rendered['doc-root'].children
assert.equal(rendered.schema_version, 2)
assert.equal(block.text, '# 見出し\n\n本文 **装飾**\n')
assert.equal(block.language, 'markdown')
assert.equal(block.key, undefined)
assert.equal(paragraph.children[0].key, undefined)
assert.match(paragraph.children[0].href, /^sarcdoc:/)
for (const kind of ['movePageReceipt', 'movePageConflict']) {
  assert.deepStrictEqual(decode(kind, wire('writes/' + kind)), expected('writes/' + kind))
}
assert.deepStrictEqual(decode('movePageReceipt', wire('writes/moveEntriesReceipt')), { suspended_tags: [] })
for (const [kind, fixture] of [['moveEntries','moveEntries'], ['moveEntries','moveEntriesLast'], ['movePage','movePage'], ['reorder','reorder'], ['create','create'], ['update','update'], ['update','title'],
  ['create','boundary-create'], ['update','boundary-update'], ['update','tag-update']]) {
  assert.deepStrictEqual(Buffer.from(encode_write(kind, expected('writes/' + fixture))), wire('writes/' + fixture))
}
const incompleteMove = expected('writes/movePage')
delete incompleteMove.anchor_key
assert.throws(() => encode_write('movePage', incompleteMove), /missing field/)
const batchMove = expected('writes/moveEntries')
for (const key of Object.keys(batchMove)) {
  const incomplete = { ...batchMove }
  delete incomplete[key]
  assert.throws(() => encode_write('moveEntries', incomplete), /missing field/)
}
const [firstSource, secondSource] = batchMove.entries
for (const key of Object.keys(firstSource)) {
  const incomplete = { ...firstSource }
  delete incomplete[key]
  assert.throws(() => encode_write('moveEntries', { ...batchMove, entries: [incomplete, secondSource] }), /missing field/)
}
for (const invalid of [
  Object.values(batchMove),
  { ...batchMove, placement: 0 },
  { ...batchMove, unexpected: true },
  { ...batchMove, entries: [Object.values(firstSource), secondSource] },
  { ...batchMove, entries: [{ ...firstSource, unexpected: true }, secondSource] },
]) {
  assert.throws(() => encode_write('moveEntries', invalid))
}
const update = expected('writes/update')
assert.deepStrictEqual(Buffer.from(encode_write('update', { ...update, tag_changes: {} })), wire('writes/update'))
// Real JS Record<string, boolean> inputs go through JSON and retain false values;
// Rust's ordered map also makes record property order irrelevant to the wire hash.
const tagUpdate = expected('writes/tag-update')
const record = Object.fromEntries(Object.entries(tagUpdate.tag_changes).reverse())
assert.deepStrictEqual(Buffer.from(encode_write('update', { ...tagUpdate, tag_changes: record })), wire('writes/tag-update'))
for (const invalid of [null, [], [true], { tag: 1 }, { tag: 'true' }, { tag: null }]) {
  assert.throws(() => encode_write('update', { ...tagUpdate, tag_changes: invalid }))
}
assert.throws(() => decode('editSnapshot', wire('writes/too-deep')), /nesting limit/)
for (const kind of ['create', 'update']) {
  const source = expected('writes/boundary-' + kind)
  source.body = expected('writes/too-deep').body
  assert.throws(() => encode_write(kind, source))
}
assert.throws(() => encode_write('bad', update), /unknown SSDF write kind/)
assert.throws(() => encode_write('update', { ...update, unexpected: true }), /unknown field/)
assert.throws(() => encode_write('update', [update.request_id, '1', null, update.body]))
assert.throws(() => encode_write('update', { ...update, body: { ...update.body, schema_version: 1 } }), /v2/)
const bad = structuredClone(update)
bad.body['doc-root'].children[1].key = bad.body['doc-root'].anchor
assert.throws(() => encode_write('update', bad), /duplicate/)
const missing = structuredClone(update)
delete missing.body['doc-root'].children[0].children[0].key
assert.throws(() => encode_write('update', missing), /missing SSDF node key/)
const badLink = structuredClone(update)
badLink.body['doc-root'].children[0].children[0].href = 'data:text/plain,example'
assert.throws(() => encode_write('update', badLink))
const cycle = { ...update }
cycle.body = cycle
assert.throws(() => encode_write('update', cycle))
const legacyRequest = require('./fixtures/legacy-table-update.json')
const originalBytes = encode_write('update', legacyRequest)
// SHA-256 of the request serialized with the pre-v4 DTO (including header: false).
assert.equal(createHash('sha256').update(originalBytes).digest('hex'),
  'c5c0a24e57c34589d95d2f3958c4399d37c4b150cfbe9b23e0c849488d008a38')
const upgraded = expected('writes/upgraded-body')
assert.deepStrictEqual(upgrade_table_body(legacyRequest.body), upgraded)
assert.deepStrictEqual(upgrade_table_body(upgraded), upgraded)
assert.deepStrictEqual(decode('editSnapshot', wire('writes/legacy-snapshot')).body, upgraded)
assert.deepStrictEqual(decode('document', wire('writes/legacy-body')), decode('document', wire('writes/upgraded-body')))
const merged = decode('document', wire('writes/merged-body'))['doc-root'].children[0]
assert.equal(merged.header_position, 'first_column')
assert.deepStrictEqual(merged.children[1], { type: 'table_row', children: [] })
assert.deepStrictEqual(merged.children[0].children[1], {
  type: 'table_cell', rowspan: 2, colspan: 2, children: [{ type: 'text', text: 'Merged body' }],
})
const crossedHeader = expected('writes/merged-body')
crossedHeader['doc-root'].children[0].header_position = 'first_row'
assert.throws(() => upgrade_table_body(crossedHeader), /header and data/)
assert.throws(() => encode_write('update', { ...legacyRequest, body: crossedHeader }), /header and data/)
const draft = structuredClone(legacyRequest.body)
draft.schema_version = 2
const draftRoot = draft['doc-root']
draftRoot.heading.title = ''
const draftTable = draftRoot.children[0]
draftTable.caption = ''
draftTable.children[1].children[0].children = [{ type: 'link', key: 'AAAAAAAAAAk', href: 'https://', children: [] }]
draftRoot.children = [{ type: 'quote', key: 'AAAAAAAAAAg', children: [draftTable] }]
const savedDraft = upgrade_table_body(draft)
assert.equal(savedDraft.schema_version, 4)
assert.equal(savedDraft['doc-root'].heading.title, '')
const restoredTable = savedDraft['doc-root'].children[0].children[0]
assert.equal(restoredTable.caption, '')
assert.deepStrictEqual(restoredTable.children[1].children[0].children, draftTable.children[1].children[0].children)
assert.deepStrictEqual(restoredTable.children[1].children[1], upgraded['doc-root'].children[0].children[1].children[1])
assert.throws(() => encode_write('update', { ...legacyRequest, body: savedDraft }))
assert.throws(() => upgrade_table_body({ ...draft, schema_version: 1 }), /link requires SSDF v2/)
delete draftTable.children[0].key
assert.throws(() => upgrade_table_body(draft), /missing SSDF node key/)
assert.deepStrictEqual(upgrade_table_body(update.body), update.body)
const linked = expected('writes/linked-body')
assert.equal(linked.schema_version, 5)
assert.deepStrictEqual(decode('editSnapshot', wire('writes/linked-snapshot')), expected('writes/linked-snapshot'))
assert.deepStrictEqual(decode('document', wire('writes/linked-body')).metadata, linked.metadata)
const linkedDraft = structuredClone(linked)
linkedDraft['doc-root'].heading.title = ''
assert.deepStrictEqual(upgrade_table_body(linkedDraft), linkedDraft)
const linkedUpdate = expected('writes/linked-update')
assert.deepStrictEqual(Buffer.from(encode_write('update', linkedUpdate)), wire('writes/linked-update'))
const clearedBody = { ...linked, metadata: { links: [] } }
const { metadata: _cleared, ...omittedBody } = clearedBody
assert.deepStrictEqual(upgrade_table_body(clearedBody), clearedBody)
assert.notDeepStrictEqual(encode_write('update', { ...linkedUpdate, body: clearedBody }),
  encode_write('update', { ...linkedUpdate, body: omittedBody }))
const ruleBody = expected('writes/rule-body')
const rule = ruleBody['doc-root'].children.at(-1)
assert.match(rule.key, /^[A-Za-z0-9_-]{11}$/)
assert.deepStrictEqual(ruleBody.metadata, linked.metadata)
assert.deepStrictEqual(upgrade_table_body(ruleBody), ruleBody)
const ruleRender = decode('document', wire('writes/rule-body'))
assert.equal(ruleRender.schema_version, 6)
assert.deepStrictEqual(ruleRender['doc-root'].children.at(-1), { type: 'horizontal_rule' })
assert.deepStrictEqual(decode('editSnapshot', wire('writes/rule-snapshot')), expected('writes/rule-snapshot'))
const ruleUpdate = expected('writes/rule-update')
assert.deepStrictEqual(Buffer.from(encode_write('update', ruleUpdate)), wire('writes/rule-update'))
const oldBody = { ...ruleBody, schema_version: 5 }
assert.throws(() => upgrade_table_body(oldBody), /horizontal_rule requires SSDF v6/)
assert.throws(() => encode_write('update', { ...ruleUpdate, body: oldBody }), /horizontal_rule requires SSDF v6/)
delete rule.key
assert.throws(() => upgrade_table_body(ruleBody), /missing SSDF node key/)
const v7Body = expected('writes/v7-body')
assert.deepStrictEqual(upgrade_table_body(v7Body), v7Body)
assert.deepStrictEqual(decode('editSnapshot', wire('writes/v7-snapshot')), expected('writes/v7-snapshot'))
const v7Update = expected('writes/v7-update')
assert.deepStrictEqual(Buffer.from(encode_write('update', v7Update)), wire('writes/v7-update'))
assert.throws(() => encode_write('update', { ...v7Update, body: { ...v7Body, schema_version: 6 } }), /SSDF v7/)
const v7Render = decode('document', wire('writes/v7-body'))
const frame = v7Body['doc-root'].children.at(-1)
for (let node = frame; node; node = node.children?.[0]) {
  assert.match(node.key, /^[A-Za-z0-9_-]{11}$/)
  delete node.key
}
assert.equal(v7Render.schema_version, 7)
assert.deepStrictEqual(v7Render['doc-root'].children.at(-1), frame)

const v8Body = expected('writes/v8-body')
const v8Update = expected('writes/v8-update')
assert.deepStrictEqual(upgrade_table_body(v8Body), v8Body)
assert.deepStrictEqual(decode('editSnapshot', wire('writes/v8-snapshot')), expected('writes/v8-snapshot'))
assert.deepStrictEqual(Buffer.from(encode_write('update', v8Update)), wire('writes/v8-update'))
const v8Render = decode('document', wire('writes/v8-body'))
const { key: imageNodeKey, ...imageSettings } = v8Body['doc-root'].children.at(-1)
assert.match(imageNodeKey, /^[A-Za-z0-9_-]{11}$/)
assert.equal(v8Render.schema_version, 8)
assert.deepStrictEqual(v8Render['doc-root'].children.at(-1), imageSettings)
assert.equal(imageSettings.image_key, '019b2a41-72c4-7000-8000-123456789abc')
const preV8 = { ...v8Body, schema_version: 7 }
assert.throws(() => upgrade_table_body(preV8), /image requires SSDF v8/)
assert.throws(() => encode_write('update', { ...v8Update, body: preV8 }), /image requires SSDF v8/)
for (const [changes, error] of [
  [{ image_key: '019b2a41-72c4-4000-8000-123456789abc' }, /UUIDv7/],
  [{ alt: '森'.repeat(31) }, /alt text/],
  [{ element_description: '森'.repeat(101) }, /element_description/],
  [{ thumbnail: { width: '0.000em' } }, /thumbnail dimension/],
  [{ children: [] }, /unknown field/],
]) {
  const malformed = structuredClone(v8Body)
  Object.assign(malformed['doc-root'].children.at(-1), changes)
  assert.throws(() => upgrade_table_body(malformed), error)
  assert.throws(() => encode_write('update', { ...v8Update, body: malformed }), error)
}
console.log('WASM verified keyed fixtures, legacy request bytes, draft migration, merged tables, links and v6–v8 nodes')
