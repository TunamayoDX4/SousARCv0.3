const assert = require('node:assert/strict')
const { readdirSync, readFileSync } = require('node:fs')
const { join } = require('node:path')

const scratch = process.argv[2]
const { decode } = require(join(scratch, 'bindings/sousarc_ssdf.js'))
const fixtures = join(scratch, 'fixtures')
const wire = (name) => readFileSync(join(fixtures, `${name}.msgpack`))
const expected = (name) => JSON.parse(readFileSync(join(fixtures, `${name}.json`), 'utf8'))

const metadata = ['workshops', 'tree', 'entries', 'hits', 'documentHeader']
for (const kind of metadata) {
  assert.deepStrictEqual(decode(kind, wire(kind)), expected(kind))
}
assert.deepStrictEqual(decode('entries', Uint8Array.of(0x90)), [])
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
  documents++
}
assert.equal(documents, 7)

const money = decode('document', wire('sprites-money'))
const section = money['doc-root'].children[1]
assert.equal(section.anchor, decode('hits', wire('hits'))[0].anchor)
assert.equal(section.children[1].anchor, '7v3sb6c6rds')
console.log('WASM decoded all seven documents and all five shared metadata response types')
