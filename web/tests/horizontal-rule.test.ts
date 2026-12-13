import assert from 'node:assert/strict'
import { test } from 'node:test'
import { NodeSelection } from 'prosemirror-state'
import { bodyToDoc, docToBody } from '../src/editor/adapter.ts'
import { newKey, schema } from '../src/editor/schema.ts'
import { EditorSession } from '../src/editor/session.ts'
import { ReaderHttpError } from '../src/reader/api.ts'
import type { BlockNode, EditableBody, EditSnapshot, Entry } from '../src/reader/types.ts'

type Block = BlockNode<true>

function body(schema_version: EditableBody['schema_version'], children: Block[] = []): EditableBody {
  return { schema_version, 'doc-root': {
    type: 'section', anchor: newKey(), heading: { level: 1, title: '本文' }, children,
  } }
}

test('a horizontal rule round-trips as a keyed, selectable leaf block', () => {
  const original = body(6, [{ type: 'horizontal_rule', key: newKey() }])
  const doc = bodyToDoc(original)
  doc.check()
  const rule = doc.child(0).child(1)
  assert.equal(rule.type, schema.nodes.horizontal_rule)
  assert.ok(rule.isBlock && rule.isLeaf && NodeSelection.isSelectable(rule))
  assert.deepEqual(rule.type.spec.toDOM?.(rule), ['hr'])
  assert.equal(rule.type.spec.parseDOM?.[0].tag, 'hr')
  assert.equal(rule.textContent, '---')
  assert.deepEqual(docToBody(doc), original)
})

test('a nested rule upgrades older bodies to v6 even when a table comes first', () => {
  const table: Block = { type: 'table', anchor: newKey(), header_position: 'none', children: [] }
  const rule: Block = { type: 'horizontal_rule', key: newKey() }
  const quote: Block = { type: 'quote', key: newKey(), children: [rule] }
  for (const version of [1, 2, 3, 4, 5] as const) {
    const original = body(version, [table, quote])
    assert.deepEqual(docToBody(bodyToDoc(original)), { ...original, schema_version: 6 })
  }
  const original = body(6)
  assert.deepEqual(docToBody(bodyToDoc(original)), original)
})

function editing(original: EditableBody) {
  const entry: Entry = { key: 'page', id: null, kind: 'page', title: '原稿', parent: 'book', workshop: 'ws', scope: null }
  let latest: EditSnapshot = { entry, revision: '0', body: original }
  const session = new EditorSession('owner', { mode: 'update', sessionId: 'rule', entry }, {
    api: {
      async parent() { return entry },
      async load() { return latest },
      async write({ payload }) {
        if ('base_revision' in payload && payload.base_revision !== latest.revision) throw new ReaderHttpError(409)
        latest = { ...latest, revision: String(Number(latest.revision) + 1), body: payload.body ?? latest.body }
        return { entry, revision: latest.revision }
      },
    },
    async openStore() {
      return { async read() { return null }, async write() {}, async remove() {}, async candidates() { return [] } }
    },
  })
  return { session, changeLinks(metadata: EditableBody['metadata']) {
    latest = { ...latest, revision: '1', body: { ...original, metadata } }
  } }
}

test('rebasing a v6 rule over a concurrent link edit preserves the rule and the version', async () => {
  const original: EditableBody = { ...body(5), metadata: { links: [{ href: 'https://example.com' }] } }
  const { session, changeLinks } = editing(original)
  await session.open()
  const rule: Block = { type: 'horizontal_rule', key: newKey() }
  const draft: EditableBody = { ...original, schema_version: 6, 'doc-root': { ...original['doc-root'], children: [rule] } }
  session.changeBody(draft)
  const metadata = { links: [] }
  changeLinks(metadata)
  await session.save()
  assert.equal(session.getSnapshot().conflict?.revision, '1')
  session.rebaseConflict()
  assert.deepEqual(session.getSnapshot().draft?.body, { ...draft, metadata })
  await session.whenQuiet()
})

test('v6 persists when the editor removes the only rule during or after saving it', async () => {
  for (const timing of ['during', 'after'] as const) {
    const original = body(1)
    const { session } = editing(original)
    await session.open()
    const rule: Block = { type: 'horizontal_rule', key: newKey() }
    session.changeBody({ ...original, schema_version: 6, 'doc-root': { ...original['doc-root'], children: [rule] } })
    const saved = session.save()
    if (timing === 'during') session.changeBody(original)
    assert.ok(await saved)
    if (timing === 'after') session.changeBody(original)
    assert.deepEqual(session.getSnapshot().draft?.body, { ...original, schema_version: 6 })
    await session.whenQuiet()
  }
})
