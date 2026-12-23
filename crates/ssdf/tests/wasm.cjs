const assert = require('node:assert/strict')
const { readdirSync, readFileSync } = require('node:fs')
const { join } = require('node:path')

const scratch = process.argv[2]
const { range_basis, analyze_overview, decode, encode_write, evaluate_functions, preview_function, ReferenceSession, summary_units, validate_draft_body } = require(join(scratch, 'bindings/sousarc_ssdf.js'))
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
  const owner = node.type === 'section' ? node : node.type === 'table' ? node.header.metadata : undefined
  if (owner) {
    const field = node.type === 'section' ? 'anchor' : 'key'
    assert.match(owner[field], /^[A-Za-z0-9_-]{11}$/)
    assert.equal(Buffer.from(owner[field], 'base64url').byteLength, 8)
    assert.ok(!seen.has(owner[field]))
    seen.add(owner[field])
    delete owner[field]
  } else {
    assert.equal(node.key, undefined)
  }
  const children = node.type === 'table' ? node.body.rows : node.type === 'table_row' ? node.cols : node.children
  children?.forEach((child) => takeAnchors(child, seen))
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

{
  const { key, body, sources } = JSON.parse(readFileSync(join(__dirname, 'fixtures/references.json'), 'utf8'))
  const refs = body['doc-root'].children
  const session = new ReferenceSession(key, body, refs)
  assert.deepEqual(session.step([]), { needed: sources.map(s => s.key), results: {} })
  const { needed, results } = session.step(sources)
  assert.deepEqual(needed, [])
  assert.deepEqual(results[refs[0].key].headings, [{ anchor: body['doc-root'].anchor, title: '第一章', level: 1, depth: 1 }])
  assert.equal(results[refs[0].key].usesRoot, true)
  assert.equal(results[refs[1].key].usesRoot, undefined)
  assert.equal(results[refs[1].key].blocks[0].children[0].children[0].text, '隊長は青葉')
  assert.deepEqual(results[refs[2].key].blocks[0].children, [])
  assert.equal(results[refs[3].key].blocks[0].children[0].type, 'small')
  assert.equal(results[refs[4].key].issue, 'unavailable')
  assert.equal(results[refs[4].key].document, undefined)
  session.free()
  const draft = new ReferenceSession('', body, [refs[0]])
  assert.equal(draft.step([]).results[refs[0].key].headings.length, 1)
  draft.free()
  assert.deepEqual(validate_draft_body(body), body)
  assert.throws(() => new ReferenceSession(key, body, [refs[0], refs[0]]))
  const bounded = new ReferenceSession(key, body, refs)
  bounded.step([])
  const limited = bounded.step(sources.map(source => ({key: source.key, limited: true}))).results
  assert.equal(limited[refs[0].key].headings.length, 1)
  assert.equal(limited[refs[1].key].issue, 'limit')
  assert.equal(limited[refs[1].key].title, undefined)
  bounded.free()
  for (const [name, original] of [['references', body], ['exports', sources[0].body]]) {
    const snapshot = decode('editSnapshot', wire('writes/' + name + '-snapshot'))
    assert.deepStrictEqual(snapshot.body, original)
    const update = expected('writes/' + name + '-update')
    assert.deepStrictEqual(Buffer.from(encode_write('update', { ...update, body: snapshot.body })),
      wire('writes/' + name + '-update'))
  }
}

// A 16-level acyclic chain must fit on the browser's WASM stack. Stop
// before asking the host to fetch the next document and retain its siblings.
{
  const key = n => '01900123-4567-7000-8000-' + String(n).padStart(12, '0')
  const next = n => ({ type: 'block_reference', key: 'Q000000001A',
    ref: { kind: 'retrieve', document: key(n + 1), target: { kind: 'section', key: 'Q000000000A' } } })
  const body = n => ({ schema_version: 11, 'doc-root': { type: 'section', anchor: 'Q000000000A',
    heading: { title: '章' + n, level: 1 }, children: [next(n)] } })
  const session = new ReferenceSession(key(1), body(1), [next(1)])
  let step = session.step([])
  for (let n = 2; n <= 17; n++) {
    assert.deepStrictEqual(step.needed, [key(n)])
    step = session.step([{ key: key(n), body: body(n), title: '文書' + n, version: '1' }])
  }
  assert.deepStrictEqual(step.needed, [])
  const result = step.results[next(1).key]
  assert.equal(result.issue, undefined)
  assert.match(JSON.stringify(result.blocks), /参照の展開上限を超えました/)
  session.free()
}

// The same outline is read once, but each successful insertion has its
// own keyed blocks and preview headings in the serialized result.
{
  const key = n => 'Q' + String(n).padStart(9, '0') + 'A'
  const refs = Array.from({ length: 512 }, (_, n) => ({
    type: 'block_reference', key: key(n + 1), ref: { kind: 'index' },
  }))
  const headings = Array.from({ length: 160 }, (_, n) => ({
    type: 'section', anchor: key(n + 513), heading: { title: '章' + n, level: 2 }, children: [],
  }))
  const body = { schema_version: 11, 'doc-root': { type: 'section', anchor: key(0),
    heading: { title: '原稿', level: 1 }, children: [...refs, ...headings] } }
  const session = new ReferenceSession('', body, refs)
  const views = Object.values(session.step([]).results)
  session.free()
  const ok = views.filter(view => !view.issue)
  const bytes = ok.reduce((sum, view) => sum + Buffer.byteLength(JSON.stringify(view)), 0)
  assert.ok(bytes <= 16 * 1024 * 1024, `successful indexes used ${bytes} bytes`)
  assert.ok(ok.length > 0 && ok.length < refs.length)
  assert.ok(ok.every(view => view.headings.length === headings.length + 1))
  assert.ok(views.every(view => !view.issue || view.issue === 'limit'))
}

const money = decode('document', wire('sprites-money'))
const section = money['doc-root'].children[1]
assert.equal(section.anchor, decode('hits', wire('hits'))[0].anchor)
assert.equal(section.children[1].header.metadata.key, '7v3sb6c6rds')

for (const name of ['snapshot', 'empty-snapshot', 'boundary-snapshot', 'tagged-snapshot', 'empty-tags-snapshot']) {
  assert.deepStrictEqual(decode('editSnapshot', wire('writes/' + name)), expected('writes/' + name))
}
const rendered = decode('document', wire('writes/body'))
const [paragraph, block] = rendered['doc-root'].children
assert.equal(rendered.schema_version, 9)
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
for (let version = 1; version <= 8; version++) {
  const body = { ...update.body, schema_version: version }
  assert.throws(() => encode_write('update', { ...update, body }))
  assert.throws(() => validate_draft_body(body))
}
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
assert.throws(() => encode_write('update', legacyRequest))
assert.throws(() => validate_draft_body(legacyRequest.body))
assert.throws(() => decode('editSnapshot', wire('writes/legacy-snapshot')))
assert.throws(() => decode('document', wire('writes/legacy-body')))

const merged = decode('document', wire('writes/merged-body'))['doc-root'].children[0]
assert.equal(merged.header.settings.header_position, 'first_column')
assert.match(merged.header.metadata.key, /^[A-Za-z0-9_-]{11}$/)
assert.deepStrictEqual(merged.body.rows[1], { type: 'table_row', cols: [{ type: 'dummy', count: 3 }] })
assert.deepStrictEqual(merged.body.rows[0].cols[1], {
  type: 'table_cell', rowspan: 2, colspan: 2, children: [
    { type: 'text', text: 'Merged body' },
  ],
})
const mergedUpdate = expected('writes/merged-update')
assert.deepStrictEqual(decode('editSnapshot', wire('writes/merged-snapshot')), expected('writes/merged-snapshot'))
assert.deepStrictEqual(Buffer.from(encode_write('update', mergedUpdate)), wire('writes/merged-update'))
const crossedHeader = expected('writes/merged-body')
crossedHeader['doc-root'].children[0].header.settings.header_position = 'first_row'
assert.throws(() => validate_draft_body(crossedHeader))
assert.throws(() => encode_write('update', { ...mergedUpdate, body: crossedHeader }))
const draft = expected('writes/merged-body')
const draftRoot = draft['doc-root']
draftRoot.heading.title = ''
const draftTable = draftRoot.children[0]
draftTable.header.metadata.display_name = ''
const draftCell = draftTable.body.rows[0].cols[0]
const linkKey = draftCell.children[0].key
draftCell.children = [{ type: 'link', key: linkKey, href: 'https://', children: [] }]
assert.deepStrictEqual(validate_draft_body(draft), draft)
assert.throws(() => encode_write('update', { ...mergedUpdate, body: draft }))
delete draftTable.body.rows[0].key
assert.throws(() => validate_draft_body(draft))
assert.deepStrictEqual(validate_draft_body(update.body), update.body)

for (const mutate of [
  table => { delete table.header },
  table => { delete table.header.metadata.key },
  table => { delete table.header.settings },
  table => { delete table.body },
  table => { delete table.body.rows },
  table => { delete table.body.rows[0].cols },
  table => { delete table.body.rows[0].cols[0].key },
  table => { delete table.body.rows[0].cols[0].children[0].key },
  table => { delete table.body.rows[0].cols[0].children },
  table => { table.body.rows[0].cols[0].children = [{type: 'paragraph', key: 'AAAAAAAAAAA', children: []}] },
  table => { table.body.rows[0].cols[0].children = [{type: 'image', key: 'AAAAAAAAAAA', image_key: '019b2a41-72c4-7000-8000-123456789abc', viewer_enabled: true, alt: '', element_description: ''}] },
  table => { table.body.rows[0].cols[1].key = table.header.metadata.key },
  table => { table.body.rows[0].cols[2].key = 'AAAAAAAAAAA' },
  table => { table.body.rows[1].cols[0].count = 2 },
  table => { table.body.rows[1].cols[0].count = 4 },
  table => { table.body.rows[1].cols = [{ type: 'dummy', count: 1 }, { type: 'dummy', count: 2 }] },
]) {
  const invalid = expected('writes/merged-body')
  mutate(invalid['doc-root'].children[0])
  assert.throws(() => validate_draft_body(invalid))
  assert.throws(() => encode_write('update', { ...mergedUpdate, body: invalid }))
}
const emptyCell = expected('writes/merged-body')
emptyCell['doc-root'].children[0].body.rows[0].cols[0].children = []
assert.deepStrictEqual(validate_draft_body(emptyCell), emptyCell)
assert.doesNotThrow(() => encode_write('update', { ...mergedUpdate, body: emptyCell }))
const linked = expected('writes/linked-body')
assert.equal(linked.schema_version, 9)
assert.deepStrictEqual(decode('editSnapshot', wire('writes/linked-snapshot')), expected('writes/linked-snapshot'))
assert.deepStrictEqual(decode('document', wire('writes/linked-body')).metadata, linked.metadata)
const linkedDraft = structuredClone(linked)
linkedDraft['doc-root'].heading.title = ''
assert.deepStrictEqual(validate_draft_body(linkedDraft), linkedDraft)
const linkedUpdate = expected('writes/linked-update')
assert.deepStrictEqual(Buffer.from(encode_write('update', linkedUpdate)), wire('writes/linked-update'))
const clearedBody = { ...linked, metadata: { links: [] } }
const { metadata: _cleared, ...omittedBody } = clearedBody
assert.deepStrictEqual(validate_draft_body(clearedBody), clearedBody)
assert.notDeepStrictEqual(encode_write('update', { ...linkedUpdate, body: clearedBody }),
  encode_write('update', { ...linkedUpdate, body: omittedBody }))
const ruleBody = expected('writes/rule-body')
const rule = ruleBody['doc-root'].children.at(-1)
assert.match(rule.key, /^[A-Za-z0-9_-]{11}$/)
assert.deepStrictEqual(ruleBody.metadata, linked.metadata)
assert.deepStrictEqual(validate_draft_body(ruleBody), ruleBody)
const ruleRender = decode('document', wire('writes/rule-body'))
assert.equal(ruleRender.schema_version, 9)
assert.deepStrictEqual(ruleRender['doc-root'].children.at(-1), { type: 'horizontal_rule' })
assert.deepStrictEqual(decode('editSnapshot', wire('writes/rule-snapshot')), expected('writes/rule-snapshot'))
const ruleUpdate = expected('writes/rule-update')
assert.deepStrictEqual(Buffer.from(encode_write('update', ruleUpdate)), wire('writes/rule-update'))
const oldBody = { ...ruleBody, schema_version: 5 }
assert.throws(() => validate_draft_body(oldBody))
assert.throws(() => encode_write('update', { ...ruleUpdate, body: oldBody }))
delete rule.key
assert.throws(() => validate_draft_body(ruleBody), /missing SSDF node key/)
const formatBody = expected('writes/format-body')
assert.deepStrictEqual(validate_draft_body(formatBody), formatBody)
assert.deepStrictEqual(decode('editSnapshot', wire('writes/format-snapshot')), expected('writes/format-snapshot'))
const formatUpdate = expected('writes/format-update')
assert.deepStrictEqual(Buffer.from(encode_write('update', formatUpdate)), wire('writes/format-update'))
assert.throws(() => encode_write('update', { ...formatUpdate, body: { ...formatBody, schema_version: 6 } }))
const formatRender = decode('document', wire('writes/format-body'))
const frame = formatBody['doc-root'].children.at(-1)
for (let node = frame; node; node = node.children?.[0]) {
  assert.match(node.key, /^[A-Za-z0-9_-]{11}$/)
  delete node.key
}
assert.equal(formatRender.schema_version, 9)
assert.deepStrictEqual(formatRender['doc-root'].children.at(-1), frame)

const imageBody = expected('writes/image-body')
const imageUpdate = expected('writes/image-update')
assert.deepStrictEqual(validate_draft_body(imageBody), imageBody)
assert.deepStrictEqual(decode('editSnapshot', wire('writes/image-snapshot')), expected('writes/image-snapshot'))
assert.deepStrictEqual(Buffer.from(encode_write('update', imageUpdate)), wire('writes/image-update'))
const imageRender = decode('document', wire('writes/image-body'))
const { key: imageNodeKey, ...imageSettings } = imageBody['doc-root'].children.at(-1)
assert.match(imageNodeKey, /^[A-Za-z0-9_-]{11}$/)
assert.equal(imageRender.schema_version, 9)
assert.deepStrictEqual(imageRender['doc-root'].children.at(-1), imageSettings)
assert.equal(imageSettings.image_key, '019b2a41-72c4-7000-8000-123456789abc')
const imageCell = imageBody['doc-root'].children[0].body.rows[0].cols[1]
const renderedCell = imageRender['doc-root'].children[0].body.rows[0].cols[1]
assert.deepStrictEqual(imageCell.children.map(node => node.type), ['text', 'inline_image', 'text'])
assert.match(imageCell.children[1].key, /^[A-Za-z0-9_-]{11}$/)
assert.notEqual(imageCell.children[1].key, imageNodeKey)
const inlineSettings = { ...imageSettings, type: 'inline_image' }
assert.deepStrictEqual(renderedCell.children[1], inlineSettings)
const imageParagraph = imageBody['doc-root'].children[1]
assert.deepStrictEqual(imageParagraph.children.map(node => node.type), ['text', 'inline_image', 'text'])
assert.match(imageParagraph.children[1].key, /^[A-Za-z0-9_-]{11}$/)
assert.notEqual(imageParagraph.children[1].key, imageCell.children[1].key)
assert.deepStrictEqual(imageRender['doc-root'].children[1].children[1], inlineSettings)
assert.deepStrictEqual(renderedCell.children[2], {
  type: 'text', text: '画像の続き',
})

const preV8 = { ...imageBody, schema_version: 7 }
assert.throws(() => validate_draft_body(preV8))
assert.throws(() => encode_write('update', { ...imageUpdate, body: preV8 }))
for (const [changes, error] of [
  [{ image_key: '019b2a41-72c4-4000-8000-123456789abc' }, /UUIDv7/],
  [{ alt: '森'.repeat(31) }, /alt text/],
  [{ element_description: '森'.repeat(101) }, /element_description/],
  [{ thumbnail: { width: '0.000em' } }, /thumbnail dimension/],
  [{ children: [] }, /unknown field/],
]) {
  for (const select of [
    body => body['doc-root'].children.at(-1),
    body => body['doc-root'].children[1].children[1],
    body => body['doc-root'].children[0].body.rows[0].cols[1].children[1],
  ]) {
    const malformed = structuredClone(imageBody)
    Object.assign(select(malformed), changes)
    assert.throws(() => validate_draft_body(malformed), error)
    assert.throws(() => encode_write('update', { ...imageUpdate, body: malformed }), error)
  }
}
for (const mutate of [
  body => { delete body['doc-root'].children[1].children[1].key },
  body => { body['doc-root'].children[1].children[1].key = imageCell.children[1].key },
  body => { body['doc-root'].children[1].children[1].type = 'image' },
  body => { body['doc-root'].children.at(-1).type = 'inline_image' },
  ...['strong', 'emphasis', 'italic', 'small', 'strike', 'ruby', 'link', 'text_color', 'background_color'].map(type => body => {
    const paragraph = body['doc-root'].children[1]
    const props = type === 'ruby' ? { reading: 'よみ' }
      : type === 'link' ? { href: 'https://example.org' }
      : type.endsWith('_color') ? { color: '#000000' } : {}
    paragraph.children = [{ type, key: paragraph.children[0].key, ...props, children: [paragraph.children[1]] }]
  }),
]) {
  const malformed = structuredClone(imageBody)
  mutate(malformed)
  assert.throws(() => validate_draft_body(malformed))
  assert.throws(() => encode_write('update', { ...imageUpdate, body: malformed }))
}

const functions = expected('writes/functions-body')
assert.deepStrictEqual(validate_draft_body(functions), functions)
const values = expected('writes/functions-results')
assert.deepStrictEqual(evaluate_functions(functions), values)
assert.deepStrictEqual(evaluate_functions(decode('document', wire('writes/functions-body'))), values)
assert.equal(evaluate_functions(functions, 'ageCell000A', 'cell_ref(self, 0, 1).number()').ageCell000A.kind, 'error')
assert.equal(evaluate_functions(functions, 'ageCell000A', '1 + 2').ageCell000A.text, '3')
assert.equal(evaluate_functions(functions, 'ageCell000A', '"日本語" + 1').ageCell000A.start, 12)
assert.equal(evaluate_functions(functions, 'heading001A', '1').heading001A.kind, 'error')
// A candidate may fit by itself but exceed the shared budget after preceding
// results. Its diagnostic must match a real evaluation of that document.
{
  const capped = structuredClone(functions)
  const cells = capped['doc-root'].children[0].body.rows[1].cols
  cells[0].children[0].children[0].text = 'x'.repeat(524288)
  cells[1].formula.source = 'cell_ref(self,0,0).text()'
  const source = 'cell_ref(self,0,0).inner()'
  const preview = evaluate_functions(capped, cells[2].key, source)
  assert.deepStrictEqual(Object.keys(preview), [cells[2].key])
  assert.match(preview[cells[2].key].message, /1 MiB/)
  cells[2] = { ...cells[1], key: cells[2].key, formula: { language_version: 1, source } }
  assert.deepStrictEqual(evaluate_functions(capped)[cells[2].key], preview[cells[2].key])
}
assert.throws(() => validate_draft_body({ ...functions, schema_version: 9 }))
assert.deepStrictEqual(functions, expected('writes/functions-body'))
assert.throws(() => evaluate_functions(functions, 'ageCell000A'))
assert.throws(() => evaluate_functions(functions, 'missing000E', '1'))
for (const source of ['=1+2', '1/0', 'cell_offset(0,0).number()', '🎨', '('.repeat(17) + '1' + ')'.repeat(17)]) {
  const problem = evaluate_functions(functions, 'doubled000A', source).doubled000A
  assert.equal(problem.kind, 'error')
  assert.ok(problem.start <= problem.end && problem.end <= Buffer.byteLength(source))
}
{
  const body = expected('writes/table-functions-body')
  const values = expected('writes/table-functions-results')
  assert.deepStrictEqual(validate_draft_body(body), body)
  assert.deepStrictEqual(evaluate_functions(body), values)
  assert.deepStrictEqual(evaluate_functions(decode('document', wire('writes/table-functions-body'))), values)
  const rows = body['doc-root'].children[1].body.rows
  for (const { cols } of rows) {
    for (const { key, formula } of cols) {
      assert.deepStrictEqual(preview_function(body, key, formula.source), {
        results: { [key]: values[key] }, languageVersion: formula.language_version,
      })
    }
  }
  // The draft stays at v10 until the exact previewed source is committed.
  const key = 'doubled000A'
  assert.deepStrictEqual(preview_function(functions, key, 'sum(column(self, "年齢"))'), {
    languageVersion: 2, results: { [key]: { kind: 'number', text: '24' } },
  })
  assert.equal(preview_function(functions, key, '"lookup_row("').languageVersion, 1)
  assert.equal(preview_function(functions, key, 'min(').languageVersion, undefined)
  assert.deepStrictEqual(functions, expected('writes/functions-body'))
  const read = source => preview_function(body, 'lookupRow0A', source).results.lookupRow0A
  const table = 'table("people0000A")'
  assert.match(read(`lookup_row(${table}, 0, "Ber", 1, "prefix", "unique").text()`).message, /複数/)
  assert.equal(read(`if_missing(lookup_row(${table}, 0, "Beryl", 1).number(), 1 / 0) + 1`).text, '25')
  assert.equal(read(`lookup_row(${table}, 0, "名前", 1).text()`).kind, 'error')
  assert.equal(read(`lookup_row(${table}, 0, "Beryl", 1, "regex").text()`).text, '24')
  for (const mutate of [
    b => { b.schema_version = 11 },
    b => { b.schema_version = 16 },
    b => { b['doc-root'].children[1].body.rows[0].cols[0].formula.language_version = 1 },
    b => { b['doc-root'].children[1].body.rows[0].cols[0].formula.language_version = 3 },
  ]) {
    const invalid = structuredClone(body)
    mutate(invalid)
    assert.throws(() => validate_draft_body(invalid))
    assert.throws(() => encode_write('update', { ...expected('writes/table-functions-update'), body: invalid }))
  }
}

{
  const key = '01900123-4567-7000-8000-000000000001'
  const body = JSON.parse(readFileSync(join(__dirname, 'fixtures/linked-inputs.json'), 'utf8'))
  const inline = body['doc-root'].children[0].children[1]
  const source = { key: inline.ref.document, title: '集計元', version: '1', body: expected('writes/table-functions-body') }
  source.body.schema_version = 13
  source.body.metadata.exports[0].target = { kind: 'cell', table: 'report0000A', key: 'totalCell0A' }
  const snapshot = structuredClone(body)
  assert.deepEqual(validate_draft_body(body), body)
  assert.equal(evaluate_functions(body).result0000A.kind, 'error')
  for (const [age, sum, plusOne] of [['24', '72', '73'], ['25', '73', '74']]) {
    source.body['doc-root'].children[0].body.rows[1].cols[1].children[0].children[0].text = age
    const display = new ReferenceSession(key, body, [inline])
    assert.deepEqual(display.step([]).needed, [source.key])
    const result = display.step([source]).results[inline.key]
    assert.equal(result.inlines[0].text, sum)
    assert.deepEqual(result.blocks, [])
    display.free()
    const calc = ReferenceSession.calculation(key, body)
    assert.deepEqual(calc.step([]).needed, [source.key])
    assert.equal(calc.step([source]).evaluation.results.result0000A.text, plusOne)
    calc.free()
  }
  const preview = ReferenceSession.calculation(key, body, 'result0000A', 'sum(column(self, 0))')
  assert.deepEqual(preview.step([]).needed, [source.key])
  const evaluation = preview.step([source]).evaluation
  assert.equal(evaluation.languageVersion, 2)
  assert.equal(evaluation.results.result0000A.text, '73')
  preview.free()
  const denied = ReferenceSession.calculation(key, body)
  assert.deepEqual(denied.step([]).needed, [source.key])
  assert.match(denied.step([{ key: source.key }]).evaluation.results.result0000A.message, /参照先を利用できません/)
  denied.free()
  assert.deepEqual(body, snapshot)
  const target = { kind: 'range', parent: 'Cell000009A',
    start: { key: 'Cell000008A', offset: 1 }, end: { key: 'Cell000008A', offset: 4 } }
  const basis = range_basis(source.key, source.body, target)
  assert.match(basis, /^[0-9a-f]{64}$/)
  inline.ref = { kind: 'retrieve', document: source.key, target, basis }
  const read = () => {
    const session = new ReferenceSession(key, body, [inline])
    assert.deepEqual(session.step([]).needed, [source.key])
    const result = session.step([source]).results[inline.key]
    session.free()
    return result
  }
  assert.equal(read().inlines[0].text, 'ery')
  source.body['doc-root'].children[0].body.rows[1].cols[0].children[0].text = 'BerylBeryl'
  assert.equal(read().issue, 'reselect')
  assert.equal(read().title, undefined)
  const write = () => encode_write('update', { ...expected('writes/table-functions-update'), body })
  assert.ok(write().length)
  delete inline.ref.basis
  assert.throws(write)
  assert.throws(() => validate_draft_body(body))
}
{
  const body = expected('writes/body-functions-body')
  const people = expected('writes/table-functions-body')['doc-root'].children[0]
  people.body.rows[2].cols[2].children = [{ type: 'text', key: 'Cell000033A', text: 'Support' }]
  body['doc-root'].children[2] = people
  const table = 'table("people0000A")'
  const first = `lookup_row(${table}, 0, "^(Beryl|Mica)$", offset(1), "regex").text()`
  const teens = String.raw`lookup_row(${table}, 1, "^1\\d$", offset(-1), "regex").text()`
  const names = `lookup_column(${table}, row_name("Beryl"), "24", row_name("Mica")).text()`
  // v0.2 examples in order. The table is local in all three placements.
  const miss = `lookup_row(${table}, 0, "missing", offset(1)).text()`
  for (const [source, text, languageVersion] of [
    [`lookup_row(${table}, 0, "Beryl", offset(1)).text()`, '24', 2],
    [`lookup_row(${table}, "名前", "Beryl", "年齢").text()`, '24', 2],
    [`lookup_row(${table}, 2, "Leader", offset(-2)).text()`, 'Beryl', 2],
    [`lookup_row(${table}, 0, "Beryl", offset(0)).text()`, 'Beryl', 2],
    [`lookup_row(${table}, 0, "Ber", offset(1), "prefix").text()`, '24', 2],
    [first, '24', 4], [teens, 'Mica', 4],
    [`lookup_column(${table}, 0, "24", offset(1)).text()`, '18', 2],
    [names, '18', 4],
    [`lookup_column(${table}, 1, "18", offset(-1)).text()`, '24', 2],
    [`if_missing(${miss}, "未登録")`, '未登録', 2],
    [`if_missing(${miss}, "")`, '', 2],
  ]) {
    for (const key of ['output0000A', 'output0001A', 'totalCell0A']) {
      assert.deepEqual(preview_function(body, key, source), {
        languageVersion, results: { [key]: { kind: 'text', text } },
      })
    }
  }
  const saved = structuredClone(body)
  const formula = saved['doc-root'].children[3].body.rows[0].cols[0].formula
  formula.source = names
  assert.throws(() => validate_draft_body(saved))
  formula.language_version = 4
  assert.throws(() => validate_draft_body(saved))
  saved.schema_version = 15
  assert.deepEqual(validate_draft_body(saved), saved)
  assert.equal(evaluate_functions(saved).totalCell0A.text, '18')
  assert.ok(encode_write('update', { ...expected('writes/body-functions-update'), body: saved }).length)
  const read = source => preview_function(body, 'totalCell0A', `if_missing(${source}, "none")`).results.totalCell0A
  const regex = pattern => first.replace('^(Beryl|Mica)$', () => pattern)
  assert.equal(read(regex('')).text, '24')
  assert.equal(read(regex('^no$')).text, 'none')
  assert.match(read(first.replace('"regex"', '"regex", "unique"')).message, /複数/)
  for (const pattern of ['[', 'あ'.repeat(1025), 'a{10000000}', '('.repeat(33) + 'a' + ')'.repeat(33)]) {
    assert.match(read(regex(pattern)).message, /正規表現/)
  }
  const rows = people.body.rows
  ;[rows[1], rows[3]] = [rows[3], rows[1]]
  assert.equal(read(names).text, '18')
  assert.equal(read(names.replace('"24"', '"Beryl"')).text, 'Mica')
  assert.match(read(names.replace('Mica', 'lost')).message, /行名/)
  rows[1].cols[0].children[0].text = 'Beryl'
  assert.match(read(names).message, /複数/)
  for (const row of rows.slice(1)) row.cols[0].children[0].text = 'a'.repeat(360_000)
  assert.match(read(regex('z$')).message, /走査量/)
}

{
  const body = expected('writes/body-functions-body')
  const values = expected('writes/body-functions-results')
  assert.deepEqual(decode('document', wire('writes/body-functions-body')), body)
  assert.deepEqual(validate_draft_body(body), body)
  assert.deepEqual(evaluate_functions(body), values)
  assert.equal(values.output0000A.text, '72')
  assert.equal(values.totalCell0A.text, '73')
  assert.equal(values.output0001A.text, '74')
  assert.equal(values.output0002A.children[0].children.length, 3)
  const write = () => encode_write('update', { ...expected('writes/body-functions-update'), body })
  assert.deepEqual(Buffer.from(write()), wire('writes/body-functions-update'))
  const [line, block, people, report] = body['doc-root'].children
  const region = line.children[1]
  const [output] = region.outputs
  const reference = report.body.rows[0].cols[0].formula.source
  assert.equal(preview_function(body, output.key, reference).results[output.key].kind, 'error')
  assert.equal(preview_function(body, output.key, 'row_index()').results[output.key].kind, 'error')
  assert.equal(preview_function(body, output.key, block.outputs[1].formula.source).results[output.key].kind, 'error')
  const preview = preview_function(body, block.outputs[0].key, reference)
  assert.equal(preview.languageVersion, 3)
  assert.equal(preview.results.output0001A.text, '73')
  assert.deepEqual(body, expected('writes/body-functions-body'))
  region.name = '年齢統計'
  output.name = '総和'
  block.outputs.reverse()
  people.body.rows[1].cols[1].children[0].children[0].text = '25'
  assert.equal(evaluate_functions(body).output0001A.text, '75')
  assert.ok(write().length)
  output.key = 'newValue00A'
  assert.equal(evaluate_functions(body).totalCell0A.kind, 'error')
  output.key = 'output0000A'
  assert.equal(evaluate_functions(body).totalCell0A.text, '74')
  output.value = '73'
  assert.throws(write)
}

{
  // Only a paragraph, with no cell or table to trigger calculation.
  const body = expected('writes/body-functions-body')
  const [line] = body['doc-root'].children.splice(0)
  body['doc-root'].children.push(line)
  const [output] = line.children[1].outputs
  output.formula = { language_version: 1, source: '1 + 2' }
  assert.deepEqual(evaluate_functions(body), { [output.key]: { kind: 'number', text: '3' } })
  const key = '01900123-4567-7000-8000-000000000001'
  const session = ReferenceSession.calculation(key, body, output.key, '"太字"')
  const preview = session.step([]).evaluation
  session.free()
  assert.deepEqual(preview.results[output.key], { kind: 'text', text: '太字' })
  assert.equal(preview.languageVersion, 1)
}

{
  const key = '01900123-4567-7000-8000-000000000001'
  const root = JSON.parse(readFileSync(join(__dirname, 'fixtures/linked-inputs.json'), 'utf8'))
  const inline = root['doc-root'].children[0].children[1]
  const body = expected('writes/body-functions-body')
  const source = { key: inline.ref.document, version: '1', title: '人物の統計', body }
  const target = { kind: 'result', region: 'region0001A', output: 'output0001A' }
  body.metadata = { exports: [{ id: inline.ref.export_id, name: '加算後', target }] }
  assert.deepEqual(validate_draft_body(body), body)
  const calc = ReferenceSession.calculation(key, root)
  assert.deepEqual(calc.step([]).needed, [source.key])
  assert.equal(calc.step([source]).evaluation.results.result0000A.text, '75')
  calc.free()
  target.output = 'output0002A'
  const block = { ...inline, type: 'block_reference' }
  root['doc-root'].children = [block]
  const display = new ReferenceSession(key, root, [block])
  assert.deepEqual(display.step([]).needed, [source.key])
  const list = display.step([source]).results[block.key].blocks
  display.free()
  assert.deepEqual(list.map(node => node.type), ['list'])
  assert.equal(list[0].children.length, 3)
  assert.doesNotMatch(JSON.stringify(list), /output0001A|list_of|Beryl.*74/)
}


{
  const key = '01900123-4567-7000-8000-000000000001'
  const root = expected('writes/direct-inputs-body')
  const input = root['doc-root'].children[0].children[1].outputs[0].formula.input
  const body = expected('writes/body-functions-body')
  const source = { key: input.document, title: '元データ', version: '1', body }
  const target = { kind: 'result', region: 'region0000A', output: 'output0000A' }
  body.metadata = { exports: [{ id: input.export_id, name: '合計', target }] }
  assert.deepEqual(validate_draft_body(root), root)
  assert.deepEqual(evaluate_functions(root), expected('writes/direct-inputs-results'))
  const run = (snapshot, ...preview) => {
    const calc = ReferenceSession.calculation(key, root, ...preview)
    assert.deepEqual(calc.step([]).needed, [input.document])
    const evaluation = calc.step([snapshot]).evaluation
    calc.free()
    return evaluation
  }
  for (const [age, next] of [['24', '73'], ['25', '74']]) {
    body['doc-root'].children[2].body.rows[1].cols[1].children[0].children[0].text = age
    const { results } = run(source)
    assert.equal(results.output0000A.text, next)
    assert.equal(results.result0000A.children[0].type, 'strong')
    assert.equal(results.result0000A.children[0].children[0].text, age)
    assert.equal(results.output0001A.children[0].type, 'table')
    const trial = run(source, 'output0000A', 'selected().number() + 1')
    assert.equal(trial.languageVersion, 4)
    assert.equal(trial.results.output0000A.text, next)
  }
  // The pattern comes from a remote cell and both row names refer to
  // the local table. Reusing its key in the source cannot redirect the read.
  const table = structuredClone(body['doc-root'].children[2])
  root['doc-root'].children.push(table)
  const lookup = 'lookup_column(table("people0000A"), row_name("Beryl"), selected().text(), row_name("Mica"), "regex").number()'
  assert.equal(run(source, 'result0000A', lookup).results.result0000A.text, '18')
  assert.match(run({ key: input.document }, 'result0000A', lookup).results.result0000A.message, /参照先/)
  root['doc-root'].children.pop()
  target.region = 'region0001A'
  target.output = 'output0002A'
  assert.match(run(source).results.output0000A.message, /参照の種類/)
  body.metadata.exports = []
  assert.match(run(source).results.output0000A.message, /輸出/)
  for (const result of Object.values(run({ key: input.document }).results)) {
    assert.equal(result.kind, 'error')
    assert.match(result.message, /参照先を利用できません/)
  }
}

// Placing a cached block is independent of computing its value. The same
// authored keys can move between a root, a quote and a list in the draft.
{
  const id = n => '01900123-4567-7000-8000-' + String(n).padStart(12, '0')
  const key = n => 'C' + String(n).padStart(9, '0') + 'A'
  const doc = (...children) => ({ schema_version: 15, 'doc-root': {
    type: 'section', anchor: key(0), heading: { title: '章', level: 1 }, children,
  } })
  const next = n => ({ type: 'block_reference', key: key(1),
    ref: { kind: 'retrieve', document: id(n + 1), target: { kind: 'section', key: key(0) } } })
  const quote = (i, child) => ({ type: 'quote', key: key(i), children: [child] })
  const list = child => ({ type: 'list', key: key(2), ordered: false, children: [
    { type: 'list_item', key: key(3), children: [child] },
  ] })
  const selected = n => ({ type: 'block_function', key: key(6), outputs: [
    { key: key(7), kind: 'blocks', formula: { language_version: 4, source: 'selected().blocks()', input: next(n).ref } },
  ] })
  const again = { type: 'block_function', key: key(8), outputs: [
    { key: key(9), kind: 'blocks', formula: { language_version: 3, source: 'result("' + key(6) + '", "' + key(7) + '", "blocks")' } },
  ] }
  const independent = { type: 'block_function', key: key(10), outputs: [
    { key: key(11), kind: 'number', formula: { language_version: 1, source: '6 * 7' } },
  ] }
  function resolve(session, mixed, shorten = false) {
    try {
      let step = session.step([])
      for (let n = 2; n <= 14; n++) {
        assert.deepEqual(step.needed, [id(n)])
        const child = quote(2, mixed && n === 8 ? selected(n) : next(n))
        const body = n === 14 ? doc({ type: 'paragraph', key: key(4),
          children: [{ type: 'text', key: key(5), text: '深さの境界' }] })
          : doc(n === 13 || (shorten && n === 12) ? child : quote(3, child))
        step = session.step([{ key: id(n), title: '参照先', version: '1', body }])
      }
      assert.deepEqual(step.needed, [])
      return step
    } finally {
      session.free()
    }
  }
  // Selecting a section inside a snippet must inherit the outer bounds,
  // even when the selector and the nested reference are in other drafts.
  for (const kind of ['snippet', 'index']) {
    const snippet = { ...next(1), ref: { kind: 'snippet', document: id(2) } }
    const session = new ReferenceSession(id(1), doc(snippet), [snippet])
    try {
      assert.deepEqual(session.step([]).needed, [id(2)])
      const second = session.step([{ key: id(2), title: 'B', version: '1', body: doc(selected(2)) }])
      assert.deepEqual(second.needed, [id(3)])
      const body = doc({ type: 'paragraph', key: key(4),
        children: [{ type: 'text', key: key(5), text: '本文C' }] },
        { ...next(3), ref: { kind, document: id(4) } })
      const end = session.step([{ key: id(3), title: 'C', version: '1', body }])
      assert.deepEqual(end.needed, [])
      assert.equal(end.results[snippet.key].issue, undefined)
      assert.match(JSON.stringify(end.results[snippet.key]), /本文C/)
    } finally {
      session.free()
    }
  }
  for (const mixed of [false, true]) {
    const ref = next(1)
    for (const [child, shorten, fits] of [
      [ref, false, true], [quote(2, ref), false, false], [list(ref), true, false], [quote(2, ref), true, true],
    ]) {
      const step = resolve(new ReferenceSession(id(1), doc(child), [ref]), mixed, shorten)
      const text = JSON.stringify(step.results[ref.key])
      assert.equal(text.includes('深さの境界'), fits)
      if (!fits) assert.match(text, /参照の展開上限を超えました|"issue":"limit"/)
    }
  }
  for (const deep of [7, 9]) {
    const shallow = deep === 7 ? 9 : 7
    const direct = selected(1)
    const root = doc(deep === 7 ? quote(2, direct) : direct, deep === 9 ? quote(2, again) : again, independent)
    const run = (...args) => resolve(ReferenceSession.calculation(id(1), root, ...args), true).evaluation
    const { results, placementIssues } = run()
    assert.deepEqual(placementIssues, { [key(deep)]: 'limit' })
    assert.equal(results[key(deep)], undefined)
    assert.equal(results[key(11)].text, '42')
    assert.match(JSON.stringify(results[key(shallow)]), /深さの境界/)
    for (const region of [direct, again]) {
      const { key: target, formula } = region.outputs[0]
      const trial = run(target, formula.source)
      assert.equal(trial.languageVersion, formula.language_version)
      if (target === key(deep)) {
        assert.deepEqual(trial.results, {})
        assert.deepEqual(trial.placementIssues, placementIssues)
      } else {
        assert.equal(trial.placementIssues, undefined)
        assert.deepEqual(Object.keys(trial.results), [target])
        assert.match(JSON.stringify(trial.results[target]), /深さの境界/)
      }
    }
  }
}

// Each selected cell starts another document's forward scan. Keep a full
// 16-formula chain on every sheet to exercise the WASM stack at the limit.
{
  const id = n => '01900123-4567-7000-8000-' + String(n).padStart(12, '0')
  const key = n => 'C' + String(n).padStart(9, '0') + 'A'
  const table = 'scores0000A'
  const sheet = n => {
    const cols = Array.from({ length: 16 }, (_, index) => ({
      type: 'function_cell', key: key(index), formula: index < 15
        ? { language_version: 4, source: `lookup_row(self, ${index + 1}, "[0-9]", ${index + 1}, "regex").number() + 1` }
        : { language_version: 4, source: 'selected().number() + 1', input: {
          kind: 'retrieve', document: id(n + 1), target: { kind: 'cell', table, key: key(0) },
        } },
    }))
    cols.push({ type: 'function_cell', key: key(16), formula: { language_version: 1, source: '1 + 2' } })
    return { schema_version: 15, 'doc-root': { type: 'section', anchor: 'reader0000A',
      heading: { level: 1, title: '記録' }, children: [
        { type: 'table', header: { metadata: { key: table }, settings: {} },
          body: { rows: [{ type: 'table_row', key: 'inputs0000A', cols }] } },
      ] } }
  }
  const session = ReferenceSession.calculation(id(1), sheet(1))
  let step = session.step([])
  for (let n = 2; n <= 17; n++) {
    assert.deepEqual(step.needed, [id(n)])
    step = session.step([{ key: id(n), title: '記録', version: '1', body: sheet(n) }])
  }
  assert.deepEqual(step.needed, [])
  const results = step.evaluation.results
  assert.match(results[key(0)].message, /参照の展開上限/)
  assert.equal(results[key(16)].text, '3')
  session.free()
}

console.log('WASM verified keyed fixtures, legacy rejection, draft validation, merged tables, links, images and SSDF v10–v15 calculations and references')
