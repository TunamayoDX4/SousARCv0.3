import './standaloneDiagnostics.ts'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import type { EditSnapshot } from '../src/reader/types.ts'

// cargo xtask test-wasm で Rust の本文・期待する保存要求・Node 用 WASM を生成する。
assert.ok(process.argv[2], 'cargo xtask test-wasm が生成した作業ディレクトリを指定してください')
const scratch = resolve(process.argv[2])
const fixtures = join(scratch, 'fixtures')
const edit = join(fixtures, 'edit')
const { decode, encode_write } = createRequire(import.meta.url)(join(scratch, 'bindings/sousarc_ssdf.js'))
const { request_id } = JSON.parse(readFileSync(join(fixtures, 'writes/update.json'), 'utf8'))
const messages = readdirSync(edit).filter(file => file.endsWith('.msgpack')).sort()
assert.equal(messages.length, 7, '既存の7本文を検証する')

for (const file of messages) {
  const name = file.slice(0, -'.msgpack'.length)
  const expected: EditSnapshot = JSON.parse(readFileSync(join(edit, name + '.json'), 'utf8'))
  const snapshot: EditSnapshot = decode('editSnapshot', readFileSync(join(edit, file)))
  assert.deepStrictEqual(snapshot, expected, name + ' の編集用デコード')
  assert.ok(snapshot.body, name + ' の本文')

  const doc = bodyToDoc(snapshot.body)
  doc.check()
  const body = docToBody(doc)
  assert.deepStrictEqual(body, expected.body, name + ' の構造・全キーを含む無編集往復')
  const bytes = encode_write('update', { request_id, base_revision: snapshot.revision, body })
  assert.deepStrictEqual(Buffer.from(bytes), readFileSync(join(edit, name + '.update')), name + ' の保存要求')
}
for (const name of ['merged', 'linked', 'image', 'functions', 'references', 'exports', 'table-functions', 'linked-inputs', 'body-functions', 'direct-inputs']) {
  const snapshot: EditSnapshot = decode('editSnapshot', readFileSync(join(fixtures, `writes/${name}-snapshot.msgpack`)))
  assert.ok(snapshot.body)
  const doc = bodyToDoc(snapshot.body)
  doc.check()
  const body = docToBody(doc)
  assert.deepStrictEqual(body, snapshot.body, name + ' の無編集往復')
  const update = JSON.parse(readFileSync(join(fixtures, `writes/${name}-update.json`), 'utf8'))
  assert.deepStrictEqual(Buffer.from(encode_write('update', { ...update, body })),
    readFileSync(join(fixtures, `writes/${name}-update.msgpack`)))
}
console.log('既存7本文、結合表、v5リンク、本文・セルのインライン画像、ブロック画像、v10関数セル、v11参照・輸出、v12検索・集計、v13文中参照、v14本文関数、v15式の入力で Rust → WASM → ProseMirror → WASM の往復と保存要求のバイト一致を確認')
