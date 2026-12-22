import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { EditorSession, getEditorSession, listCreateDrafts, releaseEditorSession, reopenCreateDraft } from '../src/editor/session.ts'
import { PageCreationStorageError, preparePageCreation, readPageCreation, submitPageCreation } from '../src/editor/pageCreation.ts'
import { onEditorTabClosed, releaseClosedEditorTabs } from '../src/editor/tabLifetime.ts'
import { EditorInputError, type EditorApi, type EditorWrite } from '../src/editor/editorApi.ts'
import type { DraftCandidate, DraftStore } from '../src/editor/draftStore.ts'
import type { EditableBody, EditSnapshot, EditorTarget, Entry, SaveReceipt } from '../src/reader/types.ts'
import { ReaderHttpError } from '../src/reader/api.ts'
import { beginEditing, closeTab, exitEditor, initialTabs, savedEditor, selectTab } from '../src/reader/tabs.ts'

const parent: Entry = { key: 'book', id: 'books', title: '親', kind: 'book', parent: null, workshop: 'ws', scope: null }
const page: Entry = { ...parent, key: 'page', id: null, parent: parent.key, kind: 'page', title: '原稿' }
const create: EditorTarget = { mode: 'create', sessionId: 'edit-create', entry: parent }
const update: EditorTarget = { mode: 'update', sessionId: 'edit-update', entry: page }
function body(title: string): EditableBody {
  return { schema_version: 10, 'doc-root': { type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title }, children: [] } }
}

test('link metadata survives draft recovery and incorporates an external link clear on rebase', async () => {
  const { session, api, server, writes } = fixture()
  const metadata = { links: [{ href: 'https://sousarc.example/?read=author%2Fbook', label: 'Book' }] }
  const original: EditableBody = { ...body('本文'), schema_version: 9, metadata }
  server.latest.body = original
  const editor = session()
  await editor.open()
  const edited: EditableBody = { ...body('追記'), metadata }
  editor.changeBody(edited)
  await editor.whenQuiet()
  const resumed = session()
  await resumed.open()
  assert.deepEqual(resumed.getSnapshot().draft?.body, edited)

  const submit = api.write
  api.write = async () => { throw new ReaderHttpError(409) }
  const cleared = { links: [] }
  server.latest = { ...server.latest, revision: '1', body: { ...original, metadata: cleared } }
  await resumed.save()
  resumed.rebaseConflict()
  api.write = submit
  await resumed.save()
  assert.deepEqual(writes[0].payload.body, { ...edited, metadata: cleared })
})

function memory() {
  const rows = new Map<string, { target: string; value: unknown; updatedAt: number }>()
  let sequence = 0
  function handle(tab: string): DraftStore {
    return {
      async read<T>(sessionId: string) {
        return structuredClone(rows.get(tab + '/' + sessionId)?.value as T ?? null)
      },
      async write(sessionId, target, value) {
        rows.set(tab + '/' + sessionId, { target, value: structuredClone(value), updatedAt: ++sequence })
      },
      async remove(sessionId) { rows.delete(tab + '/' + sessionId) },
      async candidates<T>(target: string): Promise<DraftCandidate<T>[]> {
        return Array.from(rows.entries()).filter(([, row]) => row.target === target).map(([key, row]) => ({
          candidateId: key, sessionId: key.split('/')[1], updatedAt: row.updatedAt, local: key.startsWith(tab + '/'),
          value: structuredClone(row.value as T),
        }))
      },
    }
  }
  return { rows, handle }
}

function fixture() {
  const storage = memory()
  const writes: EditorWrite[] = []
  const loads: string[] = []
  const server = { latest: { entry: page, revision: '0', body: null } as EditSnapshot }
  const api: EditorApi = {
    async findReceipt() { return null },
    async parent(key) { assert.equal(key, parent.key); return parent },
    async load(key) { loads.push(key); assert.equal(key, server.latest.entry.key); return server.latest },
    async write(command) {
      writes.push(command)
      const last = server.latest
      const entry = { ...page, title: command.payload.title ?? last.entry.title, id: command.mode === 'create' ? command.payload.id : last.entry.id }
      server.latest = {
        entry, revision: String(Number(last.revision) + 1), body: command.payload.body ?? last.body,
        short_summary: command.payload.short_summary === undefined ? last.short_summary : command.payload.short_summary || null,
        overview_markdown: command.payload.overview_markdown === undefined ? last.overview_markdown : command.payload.overview_markdown || null,
        tags: command.mode === 'update' ? (() => {
          const tags = new Map(last.tags?.map(tag => [tag.key, tag]))
          for (const [key, assigned] of Object.entries(command.payload.tag_changes ?? {})) {
            if (assigned) tags.set(key, allTags.find(tag => tag.key === key)!)
            else tags.delete(key)
          }
          return [...tags.values()]
        })() : [],
      }
      return { entry, revision: server.latest.revision }
    },
  }
  function session(target = update, tab = 'tab') {
    return new EditorSession('owner', target, { api, openStore: async () => storage.handle(tab) })
  }
  return { server, storage, api, session, writes, loads }
}

const allTags: Entry[] = [1, 2, 3, 4].map(number => ({
  key: `00000000-0000-4000-8000-00000000000${number}`, kind: 'tag', title: `タグ${number}`,
  id: null, parent: null, workshop: null, scope: 'global',
}))
const [tagA, tagB, tagC, tagD] = allTags

test('tag membership is keyed by UUID, saves only its diff and supports undo and discard', async () => {
  const { session, server, writes } = fixture()
  // An existing edge remains intact even if its tag no longer belongs in the picker.
  const dormant = { ...tagD, workshop: 'previous-workshop', scope: 'workshop' as const }
  server.latest.tags = [tagA, dormant]
  const editor = session()
  await editor.open()
  editor.changeTag({ ...tagA, title: '名前変更' }, true)
  editor.changeTag({ ...dormant }, false)
  editor.changeTag(dormant, true)
  assert.equal(editor.getSnapshot().dirty, false)
  assert.equal(await editor.save(), null)
  editor.changeTag(tagA, false)
  editor.changeTag(tagB, true)
  assert.equal(editor.getSnapshot().dirty, true)
  await editor.save()
  assert.deepEqual(writes[0], { mode: 'update', key: page.key, payload: {
    request_id: writes[0].payload.request_id, base_revision: '0', tag_changes: { [tagA.key]: false, [tagB.key]: true },
  } })
  assert.deepEqual(editor.getSnapshot().draft?.tags, [dormant, tagB])
  assert.equal(editor.getSnapshot().dirty, false)
  editor.changeTag(tagC, true)
  await editor.discard()
  assert.deepEqual(editor.getSnapshot().draft?.tags, [dormant, tagB])
  editor.changeTitle('本文側の編集')
  await editor.save()
  assert.equal(Object.hasOwn(writes[1].payload, 'tag_changes'), false)
})

test('tag conflict rebasing merges each UUID and preserves document and remote edits', async () => {
  const { session, api, server, writes } = fixture()
  server.latest.tags = [tagA, tagD]
  const editor = session()
  await editor.open()
  editor.changeTag(tagA, false)
  editor.changeTag(tagB, true)
  editor.changeShortSummary('手元の要約')
  const submit = api.write
  api.write = async () => { throw new ReaderHttpError(409) }
  server.latest = { ...server.latest, revision: '1', tags: [tagA, tagC],
    entry: { ...page, title: '外部タイトル' }, body: body('外部本文'), overview_markdown: '外部概要' }
  await editor.save()
  editor.rebaseConflict()
  assert.deepEqual(editor.getSnapshot().draft?.tags, [tagC, tagB])
  assert.equal(editor.getSnapshot().draft?.title, '外部タイトル')
  assert.deepEqual(editor.getSnapshot().draft?.body, body('外部本文'))
  assert.equal(editor.getSnapshot().draft?.short_summary, '手元の要約')
  assert.equal(editor.getSnapshot().draft?.overview_markdown, '外部概要')
  api.write = submit
  await editor.save()
  assert.deepEqual(writes[0], { mode: 'update', key: page.key, payload: {
    request_id: writes[0].payload.request_id, base_revision: '1', short_summary: '手元の要約',
    tag_changes: { [tagA.key]: false, [tagB.key]: true },
  } })
})

test('accepting latest or discarding a conflict uses its membership', async () => {
  for (const discard of [false, true]) {
    const { session, api, server } = fixture()
    server.latest.tags = [tagA]
    const editor = session()
    await editor.open()
    editor.changeTag(tagB, true)
    api.write = async () => { throw new ReaderHttpError(409) }
    server.latest = { ...server.latest, revision: '1', tags: [tagC] }
    await editor.save()
    if (discard) await editor.discard()
    else editor.useLatest()
    assert.deepEqual(editor.getSnapshot().draft?.tags, [tagC])
    assert.equal(editor.getSnapshot().dirty, false)
  }
})

test('receipt acceptance retains tag changes made while the request is in flight', async () => {
  const { session, api, server, writes } = fixture()
  server.latest.tags = [tagA]
  const submit = api.write
  const posted = Promise.withResolvers<void>()
  const respond = Promise.withResolvers<void>()
  api.write = async (command, signal) => { posted.resolve(); await respond.promise; return submit(command, signal) }
  const editor = session()
  await editor.open()
  editor.changeTag(tagA, false)
  editor.changeTag(tagB, true)
  const saving = editor.save()
  await posted.promise
  editor.changeTag(tagA, true)
  editor.changeTag(tagB, false)
  editor.changeTag(tagC, true)
  editor.changeTitle('送信後のタイトル')
  respond.resolve()
  await saving
  assert.deepEqual(editor.getSnapshot().draft?.tags, [tagA, tagC])
  assert.equal(editor.getSnapshot().dirty, true)
  await editor.save()
  assert.equal(writes[1].mode, 'update')
  assert.deepEqual(writes[1].mode === 'update' && writes[1].payload.tag_changes,
    { [tagB.key]: false, [tagA.key]: true, [tagC.key]: true })
  assert.equal(editor.getSnapshot().dirty, false)
})

test('uncertain membership requests replay exactly after reload and merge newer tags on rebase', async () => {
  const { session, api, server } = fixture()
  server.latest.tags = [tagA]
  const attempts: EditorWrite[] = []
  const receipt = { entry: page, revision: '1' }
  api.write = async command => {
    attempts.push(structuredClone(command))
    if (attempts.length === 1) throw new TypeError('response lost')
    return receipt
  }
  const editor = session()
  await editor.open()
  editor.changeTag(tagA, false)
  editor.changeTag(tagB, true)
  await editor.save()
  editor.changeTag(tagA, true)
  editor.changeTag(tagB, false)
  await editor.whenQuiet()
  server.latest = { ...server.latest, revision: '2', tags: [tagB, tagC], overview_markdown: '外部概要' }
  const resumed = session()
  await resumed.open()
  assert.equal(resumed.getSnapshot().dirty, false)
  assert.equal(resumed.getSnapshot().pending, true)
  assert.deepEqual(await resumed.save(), receipt)
  assert.deepEqual(attempts[1], attempts[0])
  assert.equal(resumed.getSnapshot().conflict?.revision, '2')
  resumed.rebaseConflict()
  assert.deepEqual(resumed.getSnapshot().draft?.tags, [tagC, tagA])
  assert.equal(resumed.getSnapshot().draft?.overview_markdown, '外部概要')
  assert.equal(resumed.getSnapshot().dirty, true)
})

test('tag-only drafts survive reload and appear among other-tab recovery candidates', async () => {
  const { session } = fixture()
  const editor = session(update, 'closed')
  await editor.open()
  editor.changeTag(tagA, true)
  await editor.whenQuiet()
  const reloaded = session(update, 'closed')
  await reloaded.open()
  assert.deepEqual(reloaded.getSnapshot().draft?.tags, [tagA])
  const other = session(update, 'other')
  await other.open()
  assert.equal(other.getSnapshot().candidates.length, 1)
  await other.restoreCandidate(other.getSnapshot().candidates[0].candidateId)
  assert.deepEqual(other.getSnapshot().draft?.tags, [tagA])
  assert.equal(other.getSnapshot().dirty, true)
})

test('old v1 and v2 drafts normalize absent tags without inventing removals or retry fields', async () => {
  for (const version of [1, 2]) {
    const { session, server, storage, api } = fixture()
    const base = { mode: 'update', entry: page, title: page.title, id: '', body: null, short_summary: '', overview_markdown: '' }
    const submitted = { ...base, title: '保存済み' }
    const command = { mode: 'update', key: page.key, payload: { request_id: 'legacy', base_revision: '0', title: submitted.title } }
    await storage.handle('tab').write(update.sessionId, 'update:' + page.key, {
      version, origin: 'update:' + page.key, base, draft: submitted, revision: '0', pending: { command, submitted },
    })
    server.latest = { ...server.latest, revision: '1', entry: { ...page, title: submitted.title }, tags: [tagA] }
    api.write = async actual => { assert.deepEqual(actual, command); return { entry: server.latest.entry, revision: '1' } }
    const editor = session()
    await editor.open()
    assert.deepEqual(editor.getSnapshot().draft?.tags, [tagA])
    await editor.save()
    assert.deepEqual(editor.getSnapshot().draft?.tags, [tagA])
    assert.equal(editor.getSnapshot().dirty, false)
  }
})

test('old non-pending drafts inherit latest membership while preserving their other edits', async () => {
  const { session, server, storage, writes } = fixture()
  const base = { mode: 'update', entry: page, title: page.title, id: '', body: null }
  await storage.handle('tab').write(update.sessionId, 'update:' + page.key, {
    version: 2, origin: 'update:' + page.key, base, draft: { ...base, title: '復元タイトル' }, revision: '0', pending: null,
  })
  server.latest = { ...server.latest, revision: '1', tags: [tagA] }
  const editor = session()
  await editor.open()
  editor.rebaseConflict()
  await editor.save()
  assert.deepEqual(editor.getSnapshot().draft?.tags, [tagA])
  assert.equal(Object.hasOwn(writes[0].payload, 'tag_changes'), false)
})

test('a legacy snapshot omitting tags cannot erase a confirmed pending membership change', async () => {
  const { session, api, server } = fixture()
  const actual = api.write
  let receipt: SaveReceipt
  api.write = async (command, signal) => {
    receipt = await actual(command, signal)
    delete server.latest.tags
    throw new TypeError('lost response')
  }
  const editor = session()
  await editor.open()
  editor.changeTag(tagA, true)
  await editor.save()
  api.write = async () => receipt
  await editor.save()
  assert.deepEqual(editor.getSnapshot().draft?.tags, [tagA])
  assert.equal(editor.getSnapshot().dirty, false)
})

test('only saved Books and Pages can change tags, including newly promoted and recovered Pages', async () => {
  const { session, server, writes } = fixture()
  const editor = session(create)
  await editor.open()
  editor.changeTag(tagA, true)
  assert.deepEqual(editor.getSnapshot().draft?.tags, [])
  assert.equal(editor.getSnapshot().dirty, false)
  editor.changeTitle('新規 Page')
  await editor.save()
  assert.equal(Object.hasOwn(writes[0].payload, 'tag_changes'), false)
  editor.changeTag(tagA, true)
  await editor.save()
  const recovered = session(create)
  await recovered.open()
  assert.deepEqual(recovered.getSnapshot().draft?.tags, [tagA])
  recovered.changeTag(tagB, true)
  await recovered.save()
  assert.deepEqual(server.latest.tags, [tagA, tagB])
  for (const entry of [parent, tagA]) {
    server.latest = { entry, revision: '0', body: null }
    const other = session({ ...update, entry, sessionId: entry.key })
    await other.open()
    other.changeTag(tagC, true)
    assert.equal(other.getSnapshot().dirty, entry.kind === 'book')
    if (entry.kind === 'book') {
      other.changeTag(page, true)
      assert.deepEqual(other.getSnapshot().draft?.tags, [tagC])
    }
  }
})

test('modal creation records the entire request before POST and replays it after a lost response', async () => {
  const { storage } = fixture()
  const store = storage.handle('tab')
  const signal = new AbortController().signal
  const request = preparePageCreation(parent.key, { title: '新規', id: '  ', short_summary: '要約', overview_markdown: '# 概要\n' })
  const payload = request.command.payload
  assert.match(payload.request_id, /^[0-9a-f-]{36}$/)
  assert.equal(payload.id, null)
  assert.equal(payload.short_summary, '要約')
  assert.equal(payload.overview_markdown, '# 概要\n')
  assert.equal(payload.body.schema_version, 10)
  const root = payload.body['doc-root']
  assert.deepEqual(root.heading, { level: 1, title: '本文' })
  assert.match(root.anchor, /^[A-Za-z0-9_-]{11}$/)
  assert.equal(root.children.length, 1)
  const paragraph = root.children[0]
  assert.equal(paragraph.type, 'paragraph')
  if (paragraph.type !== 'paragraph') assert.fail()
  assert.match(paragraph.key, /^[A-Za-z0-9_-]{11}$/)
  assert.deepEqual(paragraph.children, [])
  const receipt = { entry: page, revision: '1' }
  const accepted = new Map<string, SaveReceipt>()
  let writes = 0
  const api = { async write(command: EditorWrite) {
    const recorded = await readPageCreation(store, parent.key)
    assert.deepEqual(recorded?.command, request.command)
    assert.deepEqual(command, request.command)
    writes++
    const previous = accepted.get(command.payload.request_id)
    if (previous) return previous
    accepted.set(command.payload.request_id, receipt)
    throw new TypeError('response lost')
  } }
  await assert.rejects(submitPageCreation(store, request, signal, api), /response lost/)
  assert.equal(await readPageCreation(storage.handle('different-tab'), parent.key), null)
  assert.equal(await readPageCreation(store, page.key), null)
  const reloaded = (await readPageCreation(storage.handle('tab'), parent.key))!
  assert.deepEqual(await submitPageCreation(store, reloaded, signal, api), receipt)
  const confirmed = (await readPageCreation(store, parent.key))!
  assert.deepEqual(await submitPageCreation(store, confirmed, signal, api), receipt)
  assert.equal(writes, 2)
  assert.equal(accepted.size, 1)
})

test('page construction does not send a request when the local record cannot be written', async () => {
  const { api, storage, writes } = fixture()
  const store = storage.handle('tab')
  store.write = async () => { throw new Error('storage unavailable') }
  const request = preparePageCreation(parent.key, { title: '新規', id: '', short_summary: '', overview_markdown: '' })
  assert.equal(Object.hasOwn(request.command.payload, 'short_summary'), false)
  assert.equal(Object.hasOwn(request.command.payload, 'overview_markdown'), false)
  await assert.rejects(submitPageCreation(store, request, new AbortController().signal, api), PageCreationStorageError)
  const editor = new EditorSession('owner', create, { api, openStore: async () => store })
  await editor.open()
  editor.changeTitle('以前の下書き')
  assert.equal(await editor.save(), null)
  assert.equal(editor.getSnapshot().pending, true)
  assert.equal(writes.length, 0)
})

test('the creation dialog can reopen a closed browser tab draft after checking permission', async () => {
  const { api, session, storage } = fixture()
  const original = session(create, 'closed')
  await original.open()
  original.changeTitle('旧タイトル')
  original.changeShortSummary('以前の要約')
  original.changeOverview('## 概要')
  original.changeBody(body('以前の本文'))
  const expected = original.getSnapshot().draft
  await original.whenQuiet()
  original.dispose()

  const store = storage.handle('here')
  const [candidate] = await listCreateDrafts(store, parent)
  assert.ok(candidate.updatedAt > 0)
  const signal = new AbortController().signal
  const checkParent = api.parent
  api.parent = async () => { throw new ReaderHttpError(403) }
  await assert.rejects(reopenCreateDraft(store, parent, candidate.candidateId, signal, api), { status: 403 })
  assert.equal(storage.rows.size, 1)
  api.parent = checkParent
  const reopened = await reopenCreateDraft(store, parent, candidate.candidateId, signal, api)
  assert.notEqual(reopened.sessionId, create.sessionId)
  const restored = session(reopened, 'here')
  const readyDrafts: unknown[] = []
  restored.subscribe(() => {
    const current = restored.getSnapshot()
    if (current.phase === 'ready') readyDrafts.push(current.draft)
  })
  await restored.open()
  assert.deepEqual(readyDrafts[0], expected)
  assert.deepEqual(restored.getSnapshot().draft, expected)
  assert.deepEqual(await listCreateDrafts(store, page), [])
})

test('does not register a body on a title-only change and compares the draft on undo', async () => {
  const { session, writes } = fixture()
  const editor = session()
  const seen: string[] = []
  const unsubscribe = editor.subscribe(() => seen.push(editor.getSnapshot().phase))
  await Promise.all([editor.open(), editor.open()])
  assert.equal(editor.getSnapshot(), editor.getSnapshot())
  assert.equal(editor.getSnapshot().draft?.body, null)
  editor.changeTitle('一時変更')
  editor.changeTitle(page.title)
  assert.equal(editor.getSnapshot().dirty, false)
  assert.equal(await editor.save(), null)
  editor.changeTitle('訂正版')
  const receipt = await editor.save()
  assert.equal(receipt?.revision, '1')
  assert.equal(writes.length, 1)
  assert.equal(writes[0].mode, 'update')
  assert.equal(Object.hasOwn(writes[0].payload, 'body'), false)
  editor.addBody()
  const created = editor.getSnapshot().draft!.body!
  assert.equal(created['doc-root'].heading.title, '本文')
  assert.match(created['doc-root'].anchor, /^[A-Za-z0-9_-]{11}$/)
  assert.equal(editor.getSnapshot().draft?.title, '訂正版')
  await editor.discard()
  assert.equal(editor.getSnapshot().draft!.body, null)
  assert.equal(editor.getSnapshot().generation, 1)
  unsubscribe()
  assert.ok(seen.includes('ready'))
})

test('hydrates descriptions and clears only edited metadata on a document without a body', async () => {
  const { session, server, writes } = fixture()
  server.latest = { ...server.latest, short_summary: '最初の要約', overview_markdown: '# 概要  \n\n本文なし' }
  const editor = session()
  await editor.open()
  assert.equal(editor.getSnapshot().draft?.short_summary, '最初の要約')
  assert.equal(editor.getSnapshot().draft?.overview_markdown, '# 概要  \n\n本文なし')
  editor.changeOverview('一時変更')
  editor.changeOverview(server.latest.overview_markdown!)
  assert.equal(editor.getSnapshot().dirty, false)
  editor.changeShortSummary('')
  assert.equal((await editor.save())?.revision, '1')
  assert.deepEqual(writes[0], { mode: 'update', key: page.key, payload: {
    request_id: writes[0].payload.request_id, base_revision: '0', short_summary: '',
  } })
  assert.equal(editor.getSnapshot().draft?.body, null)
  assert.equal(editor.getSnapshot().draft?.short_summary, '')
  assert.equal(editor.getSnapshot().draft?.overview_markdown, '# 概要  \n\n本文なし')
  assert.equal(editor.getSnapshot().dirty, false)
})

test('creates a Page with both descriptions and retains newer metadata typed before its receipt', async () => {
  const { session, api, writes } = fixture()
  const submit = api.write
  const posted = Promise.withResolvers<void>()
  const respond = Promise.withResolvers<void>()
  api.write = async (command, signal) => {
    posted.resolve()
    await respond.promise
    return submit(command, signal)
  }
  const editor = session(create)
  await editor.open()
  editor.changeTitle('新規')
  editor.changeShortSummary('初稿')
  editor.changeOverview('## 星図\n\n空白  のある原文')
  const saving = editor.save()
  await posted.promise
  editor.changeShortSummary('追記')
  respond.resolve()
  assert.equal((await saving)?.revision, '1')
  assert.equal(writes[0].mode, 'create')
  assert.equal(writes[0].payload.short_summary, '初稿')
  assert.equal(writes[0].payload.overview_markdown, '## 星図\n\n空白  のある原文')
  assert.equal(editor.getSnapshot().draft?.short_summary, '追記')
  assert.equal(editor.getSnapshot().dirty, true)
  await editor.save()
  assert.deepEqual(writes[1], { mode: 'update', key: page.key, payload: {
    request_id: writes[1].payload.request_id, base_revision: '1', short_summary: '追記',
  } })
})

test('migrates v1 drafts and rebases each metadata field against the latest version', async () => {
  const { session, storage, server, writes } = fixture()
  const base = { mode: 'update', entry: page, title: page.title, id: '', body: null }
  const store = storage.handle('tab')
  await store.write(update.sessionId, 'update:' + page.key, {
    version: 1, origin: 'update:' + page.key, base, revision: '0', draft: { ...base, title: '下書き' }, pending: null,
  })
  server.latest = { ...server.latest, revision: '1', short_summary: 'サーバー側', overview_markdown: '最新の概要' }
  const editor = session()
  await editor.open()
  assert.equal(editor.getSnapshot().draft?.short_summary, 'サーバー側')
  assert.equal(editor.getSnapshot().draft?.overview_markdown, '最新の概要')
  assert.equal(editor.getSnapshot().conflict?.revision, '1')
  assert.equal((await store.read<{ version: number }>(update.sessionId))?.version, 2)
  editor.changeShortSummary('ローカル側')
  editor.rebaseConflict()
  assert.equal(editor.getSnapshot().draft?.short_summary, 'ローカル側')
  assert.equal(editor.getSnapshot().draft?.overview_markdown, '最新の概要')
  await editor.save()
  assert.deepEqual(writes[0], { mode: 'update', key: page.key, payload: {
    request_id: writes[0].payload.request_id, base_revision: '1', title: '下書き', short_summary: 'ローカル側',
  } })
})

test('migrates uncertain v1 updates without adding metadata or replaying unknown fields', async () => {
  const { session, storage, api, server } = fixture()
  const base = { mode: 'update', entry: page, title: page.title, id: '', body: null }
  const submitted = { ...base, title: '送信したタイトル' }
  const oldPayload = { request_id: 'previous', base_revision: '0', title: submitted.title }
  const store = storage.handle('tab')
  await store.write(update.sessionId, 'update:' + page.key, {
    version: 1, origin: 'update:' + page.key, base, revision: '0', draft: { ...submitted, title: '送信後の下書き' },
    pending: { submitted, command: { mode: 'update', key: page.key, payload: {
      ...oldPayload, summary: '旧要求の未定義フィールド', miscellaneous: true,
    } } },
  })
  server.latest = { ...server.latest, revision: '2', short_summary: '別端末の要約', overview_markdown: '# 別端末の概要' }
  api.write = async command => {
    assert.deepEqual(command, { mode: 'update', key: page.key, payload: oldPayload })
    return { entry: { ...page, title: submitted.title }, revision: '1' }
  }
  const first = session()
  await first.open()
  assert.equal(first.getSnapshot().pending, true)
  assert.equal(first.getSnapshot().conflict, null)
  assert.equal(first.getSnapshot().draft?.short_summary, '別端末の要約')
  await first.whenQuiet()
  const restored = session()
  await restored.open()
  restored.changeOverview('')
  assert.equal((await restored.save())?.revision, '1')
  assert.equal(restored.getSnapshot().conflict?.revision, '2')
  restored.rebaseConflict()
  assert.equal(restored.getSnapshot().draft?.title, '送信後の下書き')
  assert.equal(restored.getSnapshot().draft?.short_summary, '別端末の要約')
  assert.equal(restored.getSnapshot().draft?.overview_markdown, '')
})

test('replays uncertain v1 Page creation and loads the newly created descriptions on recovery', async () => {
  const { session, storage, server, api } = fixture()
  const base = { mode: 'create', entry: parent, title: '', id: '', body: body('本文') }
  const submitted = { ...base, title: '作成した Page' }
  const original = { parent_key: parent.key, request_id: 'previous', id: null, title: submitted.title, body: submitted.body }
  await storage.handle('tab').write(create.sessionId, 'create:' + parent.key, {
    version: 1, origin: 'create:' + parent.key, base, revision: null, draft: submitted,
    pending: { submitted, command: { mode: 'create', payload: { ...original, summary: '未定義フィールド' } } },
  })
  const receipt = { entry: { ...page, title: submitted.title }, revision: '1' }
  server.latest = { ...receipt, revision: '2', body: submitted.body, short_summary: '他端末の要約', overview_markdown: '# 追記', tags: [tagA] }
  api.write = async command => {
    assert.deepEqual(command, { mode: 'create', payload: original })
    return receipt
  }
  const editor = session(create)
  await editor.open()
  assert.equal(editor.getSnapshot().draft?.short_summary, '')
  assert.deepEqual(await editor.save(), receipt)
  assert.equal(editor.getSnapshot().draft?.entry.key, page.key)
  assert.equal(editor.getSnapshot().draft?.short_summary, '他端末の要約')
  assert.equal(editor.getSnapshot().draft?.overview_markdown, '# 追記')
  assert.deepEqual(editor.getSnapshot().draft?.tags, [tagA])
  assert.equal(editor.getSnapshot().revision, '2')
})

test('replays a v2 metadata clear and keeps local metadata changed after the lost reply', async () => {
  const { session, api, server } = fixture()
  server.latest = { ...server.latest, short_summary: '要約', overview_markdown: '削除する概要' }
  const submit = api.write
  let committed: SaveReceipt
  let firstCommand: EditorWrite
  api.write = async (command, signal) => {
    firstCommand = structuredClone(command)
    committed = await submit(command, signal)
    throw new TypeError('lost')
  }
  const first = session()
  await first.open()
  first.changeOverview('')
  assert.equal(await first.save(), null)
  first.changeShortSummary('次の要約')
  await first.whenQuiet()
  api.write = async command => {
    assert.deepEqual(command, firstCommand)
    assert.equal(command.payload.overview_markdown, '')
    assert.equal(Object.hasOwn(command.payload, 'short_summary'), false)
    return committed
  }
  const reloaded = session()
  await reloaded.open()
  assert.equal(reloaded.getSnapshot().pending, true)
  assert.equal((await reloaded.save())?.revision, '1')
  assert.equal(reloaded.getSnapshot().draft?.overview_markdown, '')
  assert.equal(reloaded.getSnapshot().draft?.short_summary, '次の要約')
  assert.equal(reloaded.getSnapshot().dirty, true)
})

test('journals the creation before POST and retains edits typed while saving after promotion', async () => {
  const { session, storage, api, writes } = fixture()
  const entered = Promise.withResolvers<void>()
  const advance = Promise.withResolvers<void>()
  const submit = api.write
  api.write = async (command, signal) => {
    const record = await storage.handle('tab').read<{ pending: { command: EditorWrite } }>(create.sessionId)
    assert.deepEqual(record?.pending.command, command)
    entered.resolve()
    await advance.promise
    return submit(command, signal)
  }
  const editor = session(create)
  await editor.open()
  editor.changeTitle('初稿')
  editor.changeId('page-id')
  const saving = editor.save()
  await entered.promise
  assert.equal(await editor.save(), null)
  editor.changeId('late-id')
  editor.changeTitle('追記')
  editor.changeBody(body('本文は別'))
  advance.resolve()
  const made = await saving
  assert.equal(made?.entry.title, '初稿')
  assert.equal(made?.entry.id, 'page-id')
  assert.equal(editor.getSnapshot().draft?.mode, 'update')
  assert.equal(editor.getSnapshot().draft?.entry.key, page.key)
  assert.equal(editor.getSnapshot().draft?.title, '追記')
  assert.equal(editor.getSnapshot().dirty, true)
  assert.equal(editor.getSnapshot().generation, 0)
  api.write = submit
  await editor.save()
  assert.equal(writes[1].mode, 'update')
  assert.deepEqual(writes[1].payload.body, body('本文は別'))
  assert.equal(editor.getSnapshot().dirty, false)
  const restoredTab = session(create)
  await restoredTab.open()
  assert.equal(restoredTab.getSnapshot().recoveredReceipt?.entry.key, page.key)
  assert.equal(restoredTab.getSnapshot().draft?.mode, 'update')
  assert.equal(writes.length, 2)
})

test('restores a created Page by UUID after it moves, including later local edits', async () => {
  const { session, server } = fixture()
  const editor = session(create)
  await editor.open()
  editor.changeTitle('初稿')
  await editor.save()
  server.latest = { ...server.latest, entry: { ...server.latest.entry, parent: 'another-book' } }

  const reopened = session(create)
  await reopened.open()
  assert.equal(reopened.getSnapshot().recoveredReceipt?.entry.parent, 'another-book')
  reopened.changeTitle('追記')
  await reopened.whenQuiet()
  server.latest = { ...server.latest, entry: { ...server.latest.entry, parent: 'another-page' } }
  const withDraft = session(create)
  await withDraft.open()
  assert.equal(withDraft.getSnapshot().draft?.entry.parent, 'another-page')
  assert.equal(withDraft.getSnapshot().draft?.title, '追記')
  assert.equal(withDraft.getSnapshot().dirty, true)
})

test('reopening after a lost receipt explicitly retries the original request despite a newer revision', async () => {
  const { session, api, server } = fixture()
  const attempts: EditorWrite[] = []
  let committed: SaveReceipt | null = null
  api.write = async command => {
    attempts.push(structuredClone(command))
    if (!committed) {
      committed = { entry: { ...page, title: '送信分' }, revision: '1' }
      server.latest = { ...committed, body: null }
      throw new TypeError('network')
    }
    return committed
  }
  const first = session()
  await first.open()
  first.changeTitle('送信分')
  assert.equal(await first.save(), null)
  first.changeTitle('次の下書き')
  await waitFor(() => first.getSnapshot().local === 'saved')
  server.latest = { entry: { ...page, title: 'さらに公開済み' }, revision: '2', body: body('外部編集') }
  const resumed = session()
  await resumed.open()
  assert.equal(attempts.length, 1)
  assert.equal(resumed.getSnapshot().pending, true)
  assert.equal(resumed.getSnapshot().conflict, null)
  assert.equal(resumed.getSnapshot().draft?.title, '次の下書き')
  assert.equal((await resumed.save())?.revision, '1')
  assert.deepEqual(attempts[0], attempts[1])
  assert.equal(resumed.getSnapshot().conflict?.revision, '2')
  resumed.rebaseConflict()
  assert.equal(resumed.getSnapshot().draft?.title, '次の下書き')
  assert.deepEqual(resumed.getSnapshot().draft?.body, body('外部編集'))
  assert.equal(resumed.getSnapshot().revision, '2')
})

test('retries an uncertain create once with the same ID and keeps the parent tab recoverable', async () => {
  const { session, api, server } = fixture()
  const attempts: EditorWrite[] = []
  const receipt = { entry: { ...page, title: 'ひとつの子' }, revision: '1' }
  api.write = async command => {
    attempts.push(structuredClone(command))
    if (attempts.length === 1) {
      server.latest = { ...receipt, body: command.payload.body! }
      throw new TypeError('lost')
    }
    return receipt
  }
  const first = session(create)
  await first.open()
  first.changeTitle('ひとつの子')
  await first.save()
  const reloaded = session(create)
  await reloaded.open()
  assert.equal(reloaded.getSnapshot().pending, true)
  assert.equal(attempts.length, 1)
  server.latest = { entry: { ...receipt.entry, title: '他端末で追記' }, revision: '2', body: body('現行') }
  const confirmed = await reloaded.save()
  assert.deepEqual(confirmed, receipt)
  assert.deepEqual(attempts[0], attempts[1])
  assert.equal(reloaded.getSnapshot().draft?.mode, 'update')
  assert.equal(reloaded.getSnapshot().revision, '2')
  assert.equal(reloaded.getSnapshot().draft?.title, '他端末で追記')
})

test('retains the unresolved request after undoing all edits and keeps the undo after confirmation', async () => {
  const { session, api } = fixture()
  const actual = api.write
  let receipt: SaveReceipt
  api.write = async (command, signal) => {
    receipt = await actual(command, signal)
    throw new TypeError('lost')
  }
  const editor = session()
  await editor.open()
  editor.changeTitle('送信済み')
  await editor.save()
  editor.changeTitle(page.title)
  assert.equal(editor.getSnapshot().dirty, false)
  assert.equal(editor.getSnapshot().pending, true)
  api.write = async () => receipt
  assert.equal((await editor.save())?.entry.title, '送信済み')
  assert.equal(editor.getSnapshot().draft?.title, page.title)
  assert.equal(editor.getSnapshot().dirty, true)
  assert.equal(editor.getSnapshot().pending, false)
})

test('on conflict rebase carries only modified fields and accepting latest clears local changes', async () => {
  const { session, api, server, writes } = fixture()
  const submit = api.write
  api.write = async () => { throw new ReaderHttpError(409) }
  const editor = session()
  await editor.open()
  editor.changeTitle('手入力')
  server.latest = { entry: page, revision: '1', body: body('別の人の本文') }
  assert.equal(await editor.save(), null)
  assert.equal(editor.getSnapshot().conflict?.revision, '1')
  assert.equal(editor.getSnapshot().draft?.body, null)
  editor.rebaseConflict()
  assert.deepEqual(editor.getSnapshot().draft?.body, server.latest.body)
  assert.equal(editor.getSnapshot().draft?.title, '手入力')
  api.write = submit
  await editor.save()
  assert.equal(writes[0].mode === 'update' && writes[0].payload.base_revision, '1')
  assert.equal(Object.hasOwn(writes[0].payload, 'body'), false)
  editor.changeBody(body('ローカル'))
  api.write = async () => { throw new ReaderHttpError(409) }
  server.latest = { entry: { ...page, title: '新しい名前' }, revision: '3', body: body('確定') }
  await editor.save()
  editor.useLatest()
  assert.equal(editor.getSnapshot().dirty, false)
  assert.equal(editor.getSnapshot().draft?.title, '新しい名前')
  assert.equal(editor.getSnapshot().conflict, null)
  assert.deepEqual(editor.getSnapshot().draft?.body, body('確定'))
})

test('retries the read after an interrupted conflict lookup without losing edits or submitting another write', async () => {
  const { session, api, server } = fixture()
  const editor = session()
  await editor.open()
  const load = api.load
  let writes = 0
  api.write = async () => { writes++; throw new ReaderHttpError(409) }
  api.load = async () => { throw new TypeError('offline') }
  editor.changeTitle('手元の下書き')
  await editor.save()
  assert.equal(editor.getSnapshot().phase, 'error')
  editor.changeTitle('追加の編集')
  server.latest = { entry: page, body: body('他端末の本文'), revision: '1' }
  api.load = load
  await editor.open()
  assert.equal(writes, 1)
  assert.equal(editor.getSnapshot().phase, 'ready')
  assert.equal(editor.getSnapshot().draft?.title, '追加の編集')
  assert.equal(editor.getSnapshot().conflict?.revision, '1')
})

test('requires an explicit choice for sibling drafts, including duplicated tabs with the same session ID', async () => {
  const { session, storage, api } = fixture()
  for (const tab of ['old-tab', 'duplicate-tab']) {
    const other = session(update, tab)
    await other.open()
    other.changeTitle(tab)
    await waitFor(() => other.getSnapshot().local === 'saved')
  }
  const here = session(update, 'here')
  await here.open()
  assert.equal(here.getSnapshot().draft?.title, page.title)
  assert.equal(here.getSnapshot().candidates.length, 2)
  const id = 'duplicate-tab/' + update.sessionId
  assert.ok(here.getSnapshot().candidates.some(candidate => candidate.candidateId === id))
  await here.restoreCandidate(id)
  assert.equal(here.getSnapshot().draft?.title, 'duplicate-tab')
  assert.equal(storage.rows.size, 3)
  await here.discard()
  assert.equal(storage.rows.size, 2)
  api.load = async () => { throw new ReaderHttpError(403) }
  const forbidden = session(update, 'duplicate-tab')
  await forbidden.open()
  assert.equal(forbidden.getSnapshot().phase, 'error')
  assert.equal(forbidden.getSnapshot().draft, null)
})

test('allows manual saves without local storage and permits correction after failed validation', async () => {
  const { api } = fixture()
  const save = api.write
  const editor = new EditorSession('owner', update, { api, openStore: async () => { throw new Error('unavailable') } })
  await editor.open()
  editor.changeTitle('編集')
  api.write = async () => { throw new EditorInputError('見出しが空です。') }
  await editor.save()
  assert.equal(editor.getSnapshot().pending, false)
  assert.equal(editor.getSnapshot().dirty, true)
  assert.match(editor.getSnapshot().problem, /見出し/)
  api.write = save
  editor.changeTitle('訂正')
  assert.equal((await editor.save())?.entry.title, '訂正')
  assert.equal(editor.getSnapshot().local, 'unavailable')
})

test('discarding the owner cancels stale in-flight requests and releases private draft contents', async () => {
  const { session, api } = fixture()
  const started = Promise.withResolvers<void>()
  const reply = Promise.withResolvers<SaveReceipt>()
  let request: AbortSignal | undefined
  api.write = async (_command, signal) => { request = signal; started.resolve(); return reply.promise }
  const editor = session()
  await editor.open()
  editor.changeTitle('非公開')
  const saving = editor.save()
  await started.promise
  editor.dispose()
  assert.equal(request?.aborted, true)
  reply.resolve({ entry: page, revision: '1' })
  assert.equal(await saving, null)
  assert.equal(editor.getSnapshot().draft, null)
  assert.equal(editor.getSnapshot().phase, 'error')
})

test('releases only editors removed from the tab list, including returning to the reader', () => {
  const closed: string[][] = []
  const stop = onEditorTabClosed((owner, id) => { closed.push([owner, id]) })
  try {
    const created = beginEditing(initialTabs(), 1, create)
    const child = created.active
    let before = releaseClosedEditorTabs('owner', new Set(), created.tabs)
    before = releaseClosedEditorTabs('owner', before, selectTab(created, 1).tabs)
    before = releaseClosedEditorTabs('owner', before, [...created.tabs].reverse())
    const promoted = savedEditor(created, child, create.sessionId, page)
    before = releaseClosedEditorTabs('owner', before, promoted.tabs)
    assert.deepEqual(closed, [])
    before = releaseClosedEditorTabs('owner', before, exitEditor(promoted, child, create.sessionId).tabs)
    assert.deepEqual(closed, [['owner', create.sessionId]])
    const editing = beginEditing(initialTabs(), 1, update)
    before = releaseClosedEditorTabs('owner', before, editing.tabs)
    releaseClosedEditorTabs('owner', before, closeTab(editing, 1).tabs)
    assert.deepEqual(closed, [['owner', create.sessionId], ['owner', update.sessionId]])
  } finally {
    stop()
  }
})

test('a release cannot dispose a reattached session or another owner with the same tab ID', async () => {
  const first = getEditorSession('one', update)
  const other = getEditorSession('two', update)
  const releasing = releaseEditorSession('one', update.sessionId)
  assert.equal(getEditorSession('one', update), first)
  await releasing
  assert.equal(first.getSnapshot().phase, 'loading')
  await releaseEditorSession('one', update.sessionId)
  assert.equal(first.getSnapshot().phase, 'error')
  assert.notEqual(getEditorSession('one', update), first)
  assert.equal(getEditorSession('two', update), other)
  await Promise.all(['one', 'two'].map(owner => releaseEditorSession(owner, update.sessionId)))
})

test('closing during a save waits for its receipt and the later local draft to reach storage', async () => {
  const { api, storage } = fixture()
  const submit = api.write
  const posted = Promise.withResolvers<void>()
  const reply = Promise.withResolvers<void>()
  const writing = Promise.withResolvers<void>()
  const commit = Promise.withResolvers<void>()
  let responded = false
  api.write = async (command, signal) => {
    posted.resolve()
    await reply.promise
    responded = true
    return submit(command, signal)
  }
  const store = storage.handle('tab')
  const write = store.write
  store.write = async (sessionId, targetKey, value) => {
    if (responded) {
      writing.resolve()
      await commit.promise
    }
    await write(sessionId, targetKey, value)
  }
  const editor = new EditorSession('owner', create, { api, openStore: async () => store })
  await editor.open()
  editor.changeTitle('送信分')
  const saving = editor.save()
  await posted.promise
  editor.changeTitle('次の下書き')
  const closing = editor.whenQuiet().then(() => editor.dispose())
  await new Promise(resolve => setImmediate(resolve))
  assert.equal(editor.getSnapshot().saving, true)
  const pending = await store.read<{ pending: { command: EditorWrite } }>(create.sessionId)
  assert.equal(pending?.pending.command.payload.title, '送信分')
  reply.resolve()
  await writing.promise
  await new Promise(resolve => setImmediate(resolve))
  assert.equal(editor.getSnapshot().saving, true)
  commit.resolve()
  assert.equal((await saving)?.entry.title, '送信分')
  await closing
  assert.equal(editor.getSnapshot().draft, null)
  const stored = await store.read<{ draft: { title: string; mode: string }; revision: string; pending: unknown }>(create.sessionId)
  assert.equal(stored?.draft.mode, 'update')
  assert.equal(stored?.draft.title, '次の下書き')
  assert.equal(stored?.revision, '1')
  assert.equal(stored?.pending, null)
})

test('closing during draft recovery waits for its permission check and keeps the recovered draft', async () => {
  const { api, session, storage } = fixture()
  const source = session(update, 'source')
  await source.open()
  source.changeTitle('別のタブの下書き')
  await source.whenQuiet()
  const current = session()
  await current.open()
  const started = Promise.withResolvers<void>()
  const resume = Promise.withResolvers<void>()
  const load = api.load
  api.load = async (key, signal) => {
    started.resolve()
    await resume.promise
    return load(key, signal)
  }
  const recovery = current.restoreCandidate(current.getSnapshot().candidates[0].candidateId)
  await started.promise
  const closing = current.whenQuiet().then(() => current.dispose())
  await new Promise(resolve => setImmediate(resolve))
  assert.equal(current.getSnapshot().phase, 'ready')
  resume.resolve()
  await Promise.all([closing, recovery])
  assert.equal(current.getSnapshot().draft, null)
  const stored = await storage.handle('tab').read<{ draft: { title: string } }>(update.sessionId)
  assert.equal(stored?.draft.title, '別のタブの下書き')
})

test('closing waits for the initial read while logout aborts it without restoring private contents', async () => {
  const { api, session } = fixture()
  const started = Promise.withResolvers<AbortSignal>()
  const reply = Promise.withResolvers<EditSnapshot>()
  api.load = (_key, signal) => { started.resolve(signal); return reply.promise }
  const editor = session()
  const states: string[] = []
  editor.subscribe(() => states.push(editor.getSnapshot().phase))
  const opening = editor.open()
  const signal = await started.promise
  const closing = editor.whenQuiet().then(() => editor.dispose())
  await new Promise(resolve => setImmediate(resolve))
  assert.equal(signal.aborted, false)
  editor.dispose()
  assert.equal(signal.aborted, true)
  reply.resolve({ entry: page, revision: '1', body: body('保護された本文') })
  await Promise.all([closing, opening])
  assert.equal(states.includes('ready'), false)
  assert.equal(editor.getSnapshot().draft, null)
})

async function waitFor(check: () => boolean) {
  for (let i = 0; i < 20 && !check(); i++) await new Promise(resolve => setImmediate(resolve))
  assert.ok(check())
}

function legacyPending(mode: 'create' | 'update') {
  const entry = mode === 'create' ? parent : page
  const origin = mode + ':' + entry.key
  const base = { mode, entry, title: entry.title, id: '', body: { ...body('本文'), schema_version: 1 } }
  const table = {
    type: 'table', anchor: 'AAAAAAAAAAE', caption: '月の名前', header_position: 'first_row',
    children: [{ type: 'table_row', key: 'AAAAAAAAAAI', children: [
      { type: 'table_cell', key: 'AAAAAAAAAAM', children: [{ type: 'text', key: 'AAAAAAAAAAQ', text: '月影' }] },
    ] }],
  }
  const submitted = { ...base, title: '送信分', body: {
    schema_version: 4, 'doc-root': { ...base.body['doc-root'], children: [table] },
  } }
  const payload = { title: submitted.title, body: submitted.body, request_id: 'before-v9' }
  const command = mode === 'create'
    ? { mode, payload: { ...payload, parent_key: entry.key, id: null } }
    : { mode, key: entry.key, payload: { ...payload, base_revision: '0' } }
  return { version: 2, origin, base, draft: { ...submitted, title: '送信後の編集' },
    pending: { command, submitted }, revision: mode === 'create' ? null : '0' }
}

test('unacknowledged legacy update becomes a v10 draft and needs an explicit fresh request', async () => {
  const { storage, session, api, writes } = fixture()
  const old = legacyPending('update')
  const store = storage.handle('tab')
  await store.write(update.sessionId, old.origin, old)
  let lookups = 0
  api.findReceipt = async command => {
    assert.deepEqual(command, old.pending.command)
    lookups++
    return null
  }
  const editor = session()
  await editor.open()
  assert.equal(lookups, 1)
  assert.equal(writes.length, 0)
  assert.equal(editor.getSnapshot().pending, false)
  assert.equal(editor.getSnapshot().dirty, true)
  const migrated = editor.getSnapshot().draft?.body
  assert.equal(migrated?.schema_version, 10)
  const table = migrated!['doc-root'].children[0]
  if (table.type !== 'table') assert.fail()
  assert.deepEqual(table.header.metadata, { key: 'AAAAAAAAAAE', display_name: '月の名前' })
  const cell = table.body.rows[0].cols[0]
  if (cell.type !== 'table_cell') assert.fail()
  assert.deepEqual(cell.children, [{ type: 'text', key: 'AAAAAAAAAAQ', text: '月影' }])
  assert.deepEqual((await store.read<{ draft: { body: unknown } }>(update.sessionId))?.draft.body, migrated)
  await editor.save()
  assert.equal(writes.length, 1)
  assert.notEqual(writes[0].payload.request_id, old.pending.command.payload.request_id)
  assert.deepEqual(writes[0].payload.body, migrated)
})

function previewTable() {
  return {
    schema_version: 9, 'doc-root': { ...body('本文')['doc-root'], children: [{
      type: 'table', header: { metadata: { key: 'AAAAAAAAAAE' }, settings: {} },
      body: { rows: [{ type: 'table_row', key: 'AAAAAAAAAAI', cols: [{
        type: 'table_cell', key: 'AAAAAAAAAAM', children: [{
          type: 'paragraph', key: 'AAAAAAAAAAU',
          children: [{ type: 'text', key: 'AAAAAAAAAAQ', text: '月影' }],
        }],
      }] }] },
    }] },
  }
}

test('preview v9 recovery checks the original receipt and preserves edits after submission', async () => {
  for (const completed of [true, false]) {
    const { storage, session, api, server, writes } = fixture()
    const old = legacyPending('update')
    Object.assign(old.base.body, previewTable())
    Object.assign(old.pending.submitted.body, previewTable())
    const edited = previewTable()
    edited['doc-root'].children[0].body.rows[0].cols[0].children[0].children[0].text = '追記'
    const record = { ...old, draft: { ...old.draft, body: edited } }
    const store = storage.handle('tab')
    await store.write(update.sessionId, record.origin, record)
    let lookups = 0
    api.findReceipt = async command => {
      assert.deepEqual(command, old.pending.command)
      lookups++
      return completed ? { entry: page, revision: '1' } : null
    }
    if (completed) server.latest = { ...server.latest, revision: '1', body: body('保存済み') }
    const editor = session()
    await editor.open()
    assert.equal(lookups, 1)
    assert.equal(writes.length, 0)
    assert.equal(editor.getSnapshot().pending, false)
    assert.equal(editor.getSnapshot().dirty, true)
    const table = editor.getSnapshot().draft?.body?.['doc-root'].children[0]
    if (table?.type !== 'table') assert.fail()
    const cell = table.body.rows[0].cols[0]
    if (cell.type !== 'table_cell') assert.fail()
    assert.deepEqual(cell.children, [{ type: 'text', key: 'AAAAAAAAAAQ', text: '追記' }])
    await editor.save()
    assert.equal(writes.length, 1)
    assert.notEqual(writes[0].payload.request_id, old.pending.command.payload.request_id)
  }
})

test('legacy create retains the original on lookup failure and reconciles a committed receipt without a second POST', async () => {
  const { storage, session, api, writes, server } = fixture()
  const old = legacyPending('create')
  const store = storage.handle('tab')
  await store.write(create.sessionId, old.origin, old)
  const editor = session(create)
  api.findReceipt = async () => { throw new Error('offline') }
  await editor.open()
  assert.equal(editor.getSnapshot().phase, 'error')
  assert.match(editor.getSnapshot().problem, /元の下書き/)
  assert.deepEqual(await store.read(create.sessionId), old)
  const receipt = { entry: { ...page, title: old.pending.submitted.title }, revision: '1' }
  server.latest = { ...receipt, body: body('保存済み') }
  api.findReceipt = async command => {
    assert.deepEqual(command, old.pending.command)
    return receipt
  }
  await editor.open()
  assert.deepEqual(editor.getSnapshot().recoveredReceipt, receipt)
  assert.equal(editor.getSnapshot().draft?.mode, 'update')
  assert.equal(editor.getSnapshot().draft?.title, '送信後の編集')
  assert.deepEqual(editor.getSnapshot().draft?.body, server.latest.body)
  assert.equal(editor.getSnapshot().dirty, true)
  assert.equal(writes.length, 0)
  await editor.save()
  assert.equal(writes[0].mode, 'update')
})

test('a failed validation leaves the original draft intact and never sends an old body', async () => {
  const { api, storage, writes } = fixture()
  const old = legacyPending('update')
  const store = storage.handle('tab')
  await store.write(update.sessionId, old.origin, old)
  const editor = new EditorSession('owner', update, { api, openStore: async () => store,
    validateDraft: async () => { throw new Error('invalid draft') } })
  await editor.open()
  assert.equal(editor.getSnapshot().phase, 'error')
  assert.deepEqual(await store.read(update.sessionId), old)
  assert.equal(writes.length, 0)
})

for (const legacy of [{ schema_version: 1 }, previewTable()]) {
  for (const completed of [true, false]) {
    test(`v${legacy.schema_version} modal creation checks its original receipt (completed=${completed}) before sending`, async () => {
      const { api, storage, writes } = fixture()
      const store = storage.handle('tab')
      const request = preparePageCreation(parent.key, { title: '新規', id: '', short_summary: '', overview_markdown: '' })
      Object.assign(request.command.payload.body, legacy)
      const original = structuredClone(request.command)
      api.findReceipt = async command => {
        assert.deepEqual(command, original)
        return completed ? { entry: page, revision: '1' } : null
      }
      await submitPageCreation(store, request, new AbortController().signal, api)
      assert.equal(writes.length, completed ? 0 : 1)
      if (!completed) {
        assert.notEqual(writes[0].payload.request_id, original.payload.request_id)
        assert.equal(writes[0].payload.body?.schema_version, 10)
      }
    })
  }
}

test('opening v9 and changing only title or tags keeps the stored body until the first content save', async () => {
  const { server, session, writes } = fixture()
  const original: EditableBody = { ...body('既存'), schema_version: 9 }
  server.latest.body = original
  const editor = session()
  await editor.open()
  assert.equal(editor.getSnapshot().dirty, false)
  editor.changeTitle('改題')
  editor.changeTag(tagA, true)
  await editor.save()
  assert.equal(Object.hasOwn(writes[0].payload, 'body'), false)
  assert.equal(server.latest.body, original)
  editor.changeBody({ ...body('本文を編集'), schema_version: 9 })
  await editor.save()
  assert.deepEqual(writes[1].payload.body, body('本文を編集'))
})

test('a pending inline v9 request is reconciled before promoting the draft and generating a new request ID', async () => {
  for (const completed of [true, false]) {
    const { api, server, storage, session, writes } = fixture()
    const base = { mode: 'update', entry: page, title: page.title, id: '', body: { ...body('旧本文'), schema_version: 9 } }
    const submitted = { ...base, body: { ...body('送信分'), schema_version: 9 } }
    const command = { mode: 'update', key: page.key, payload: {
      request_id: 'version-nine', base_revision: '0', body: submitted.body,
    } }
    const draft = { ...submitted, body: { ...body('後から入力'), schema_version: 9 } }
    const record = { version: 2, origin: 'update:' + page.key, revision: '0', base, draft, pending: { command, submitted } }
    await storage.handle('tab').write(update.sessionId, record.origin, record)
    let checked = 0
    api.findReceipt = async sent => {
      checked++
      assert.deepEqual(sent, command)
      if (!completed) return null
      server.latest = { entry: page, revision: '1', body: body('送信分') }
      return { entry: page, revision: '1' }
    }
    const editor = session()
    await editor.open()
    assert.equal(checked, 1)
    assert.equal(editor.getSnapshot().pending, false)
    assert.deepEqual(editor.getSnapshot().draft?.body, body('後から入力'))
    assert.equal(writes.length, 0)
    await editor.save()
    const write = writes[0]
    assert.equal(write.mode, 'update')
    assert.equal(write.payload.base_revision, completed ? '1' : '0')
    assert.notEqual(write.payload.request_id, command.payload.request_id)
    assert.deepEqual(write.payload.body, body('後から入力'))
  }
})

const exported: EditableBody = {
  ...body('本文'), schema_version: 11,
  metadata: {
    links: [{ href: 'https://example.com' }],
    exports: [{ id: '01900123-4567-7000-8000-000000000001', name: '最初', target: { kind: 'heading', key: 'AAAAAAAAAAA' } }],
  },
}

test('pending v11 writes reopen and retry exactly, even when the author undoes the first export while saving', async () => {
  const { session, server, api, writes } = fixture()
  server.latest.body = body('本文')
  const editor = session()
  await editor.open()
  const write = api.write
  let lost: EditorWrite | undefined
  api.write = async command => { lost = command; throw new Error('offline') }
  editor.changeBody(exported)
  await editor.save()
  assert.equal(editor.getSnapshot().pending, true)
  editor.changeBody(body('本文'), true)
  await editor.whenQuiet()
  api.findReceipt = async () => { throw new Error('must not migrate a v11 request') }
  api.write = write
  const resumed = session()
  await resumed.open()
  assert.equal(resumed.getSnapshot().pending, true)
  await resumed.save()
  assert.deepEqual(writes[0], lost)
  assert.deepEqual(resumed.getSnapshot().draft?.body, { ...body('本文'), schema_version: 11, metadata: { links: exported.metadata?.links, exports: [] } })
  await resumed.save()
  assert.deepEqual(writes[1].payload.body?.metadata?.exports, [])
  assert.equal(writes[1].payload.body?.schema_version, 11)
})

test('rebase merges an export-only change with remote links and prose, without downgrading later edits', async () => {
  const { session, server, api, writes } = fixture()
  server.latest.body = exported
  const editor = session()
  await editor.open()
  editor.changeBody({ ...exported, metadata: { ...exported.metadata, exports: [] } })
  const write = api.write
  api.write = async () => { throw new ReaderHttpError(409) }
  server.latest = { ...server.latest, revision: '1', body: {
    ...body('別の本文'), schema_version: 11, metadata: { ...exported.metadata, links: [] },
  } }
  await editor.save()
  editor.rebaseConflict()
  api.write = write
  await editor.save()
  assert.deepEqual(writes[0].payload.body, { ...body('別の本文'), schema_version: 11, metadata: { links: [], exports: [] } })
  editor.changeBody(body('次'))
  assert.equal(editor.getSnapshot().draft?.body?.schema_version, 11)
})

test('a conflicting older draft cannot overwrite new v11 prose via rebase', async () => {
  const { session, server, api } = fixture()
  server.latest.body = body('旧本文')
  const editor = session()
  await editor.open()
  editor.changeBody(body('編集中'))
  api.write = async () => { throw new ReaderHttpError(409) }
  server.latest = { ...server.latest, revision: '1', body: exported }
  await editor.save()
  editor.rebaseConflict()
  assert.ok(editor.getSnapshot().conflict)
  assert.match(editor.getSnapshot().problem, /v11/)
  assert.deepEqual(editor.getSnapshot().draft?.body, body('編集中'))
})

test('a broken local export remains recoverable but cannot be submitted until repaired or removed', async () => {
  const { session, server, writes } = fixture()
  server.latest.body = exported
  const editor = session()
  await editor.open()
  const broken: EditableBody = { ...exported, 'doc-root': { ...exported['doc-root'], anchor: 'BBBBBBBBBBA' } }
  editor.changeBody(broken)
  await editor.whenQuiet()
  const restored = session()
  await restored.open()
  assert.deepEqual(restored.getSnapshot().draft?.body, broken)
  assert.equal(await restored.save(), null)
  assert.match(restored.getSnapshot().problem, /輸出一覧/)
  assert.equal(writes.length, 0)
  restored.changeBody({ ...broken, metadata: { ...broken.metadata, exports: [] } })
  assert.ok(await restored.save())
  assert.deepEqual(writes[0].payload.body?.metadata, { links: exported.metadata?.links, exports: [] })
})

for (const schema_version of [11, 12, 13, 14, 15] as const) test(`v${schema_version} page creation retains the request ID`, async () => {
  const { storage, api, writes } = fixture()
  const creation = preparePageCreation(parent.key, { title: '参照', id: '', short_summary: '', overview_markdown: '' })
  creation.command.payload.body = { ...exported, schema_version }
  const expected = structuredClone(creation.command)
  api.findReceipt = async () => { throw new Error('unexpected migration') }
  await submitPageCreation(storage.handle('tab'), creation, new AbortController().signal, api)
  assert.deepEqual(writes, [expected])
})

test('metadata omission and explicit clearing are independent for links and exports', async () => {
  const { session, server, writes } = fixture()
  server.latest.body = exported
  const editor = session()
  await editor.open()
  editor.changeBody({ ...exported, metadata: { links: [] } })
  await editor.save()
  assert.deepEqual(writes[0].payload.body?.metadata, { links: [], exports: exported.metadata?.exports })
  editor.changeBody({ ...exported, metadata: { exports: [] } })
  await editor.save()
  assert.deepEqual(writes[1].payload.body?.metadata, { links: [], exports: [] })
})

const exportA = exported.metadata!.exports![0]
const exportB = { ...exportA, id: '01900123-4567-7000-8000-000000000002', name: '別の定義' }
const renamedA = { ...exportA, name: '改名後' }
function withExports(...exports: typeof exportA[]): EditableBody {
  return { ...exported, metadata: { ...exported.metadata, exports } }
}

async function exportConflict(base: EditableBody, draft: EditableBody, latest: EditableBody) {
  const setup = fixture()
  const { server, session, api } = setup
  server.latest.body = base
  const editor = session()
  await editor.open()
  editor.changeBody(draft)
  const submit = api.write
  api.write = async () => { throw new ReaderHttpError(409) }
  server.latest = { ...server.latest, revision: '1', body: latest }
  await editor.save()
  assert.equal(editor.getSnapshot().conflict?.revision, '1')
  api.write = submit
  return { ...setup, editor }
}

test('rebasing a rename preserves a different export added on the server through save and reload', async () => {
  const { editor, session, writes } = await exportConflict(exported, withExports(renamedA), withExports(exportA, exportB))
  editor.rebaseConflict()
  await editor.save()
  assert.deepEqual(writes[0].payload.body, withExports(renamedA, exportB))
  const reopened = session()
  await reopened.open()
  assert.deepEqual(reopened.getSnapshot().draft?.body, withExports(renamedA, exportB))
  assert.equal(reopened.getSnapshot().revision, '2')
})

test('adding an export never resurrects a remotely removed ID, even with the same name', async () => {
  const added = { ...exportB, name: exportA.name }
  const { editor, writes } = await exportConflict(exported, withExports(exportA, added), withExports())
  editor.rebaseConflict()
  await editor.save()
  assert.deepEqual(writes[0].payload.body, withExports(added))
})

test('a local removal keeps an independent remote rename', async () => {
  const { editor, writes } = await exportConflict(withExports(exportA, exportB), exported, withExports(renamedA, exportB))
  editor.rebaseConflict()
  await editor.save()
  assert.deepEqual(writes[0].payload.body, withExports(renamedA))
})

test('each divergent export needs a choice, and changing one draft definition resets only that choice', async () => {
  const remoteA = { ...exportA, name: 'サーバー側' }
  const remoteB = { ...exportB, target: { kind: 'section' as const, key: 'AAAAAAAAAAA' } }
  const { editor, session, writes } = await exportConflict(withExports(exportA, exportB),
    withExports(renamedA), withExports(remoteA, remoteB))
  const conflicts = () => editor.getSnapshot().exportConflicts
  assert.deepEqual(conflicts().map(item => [item.id, item.draft, item.latest]), [
    [exportA.id, renamedA, remoteA], [exportB.id, undefined, remoteB],
  ])
  editor.chooseExport(exportB.id, 'latest')
  editor.rebaseConflict()
  assert.equal(editor.getSnapshot().revision, '0')
  assert.equal(await editor.save(), null)
  editor.chooseExport(exportA.id, 'draft')
  editor.changeTitle('手元の題名')
  assert.deepEqual(conflicts().map(item => item.choice), ['draft', 'latest'])
  const revised = { ...renamedA, name: '再改名' }
  editor.changeBody(withExports(revised))
  assert.deepEqual(conflicts().map(item => item.choice), [undefined, 'latest'])
  editor.rebaseConflict()
  assert.equal(editor.getSnapshot().conflict?.revision, '1')
  editor.chooseExport(exportA.id, 'draft')
  editor.rebaseConflict()
  assert.deepEqual(conflicts(), [])
  await editor.whenQuiet()
  const resumed = session()
  await resumed.open()
  await resumed.save()
  assert.equal(writes.length, 1)
  assert.equal(writes[0].mode, 'update')
  assert.equal(writes[0].payload.base_revision, '1')
  assert.equal(writes[0].payload.title, '手元の題名')
  assert.deepEqual(writes[0].payload.body, withExports(revised, remoteB))
})

test('choosing a local removal clears the last server export explicitly', async () => {
  const { editor, writes } = await exportConflict(exported, withExports(), withExports(renamedA))
  editor.chooseExport(exportA.id, 'draft')
  editor.rebaseConflict()
  await editor.save()
  assert.deepEqual(writes[0].payload.body, withExports())
})

test('choosing a remote removal keeps independent local additions after conflict recovery', async () => {
  const removed = { ...exported, metadata: { links: exported.metadata?.links } }
  const { editor, session, writes } = await exportConflict(exported, withExports(renamedA, exportB), removed)
  editor.chooseExport(exportA.id, 'draft')
  await editor.whenQuiet()
  const resumed = session()
  await resumed.open()
  assert.equal(resumed.getSnapshot().exportConflicts.length, 1)
  assert.equal(resumed.getSnapshot().exportConflicts[0].choice, undefined)
  resumed.chooseExport(exportA.id, 'latest')
  resumed.rebaseConflict()
  await resumed.save()
  assert.deepEqual(writes[0].payload.body, withExports(exportB))
})

test('identical edits merge without choices or redundant writes, including remote omission after removal', async () => {
  const { editor } = await exportConflict(withExports(exportA, exportB), withExports(renamedA),
    withExports({ target: renamedA.target, name: renamedA.name, id: renamedA.id }))
  assert.deepEqual(editor.getSnapshot().exportConflicts, [])
  editor.rebaseConflict()
  assert.equal(editor.getSnapshot().dirty, false)
  const removed = { ...exported, metadata: { links: exported.metadata?.links } }
  const { editor: cleared } = await exportConflict(exported, withExports(), removed)
  cleared.rebaseConflict()
  assert.equal(cleared.getSnapshot().dirty, false)
})

test('concurrent creation with the same ID and name but different targets requires a choice', async () => {
  const section = { ...exportA, target: { kind: 'section' as const, key: 'AAAAAAAAAAA' } }
  const { editor } = await exportConflict(withExports(), exported, withExports(section))
  editor.rebaseConflict()
  assert.equal(editor.getSnapshot().exportConflicts[0].id, exportA.id)
  editor.chooseExport(exportA.id, 'latest')
  editor.rebaseConflict()
  assert.equal(editor.getSnapshot().dirty, false)
  assert.deepEqual(editor.getSnapshot().draft?.body, withExports(section))
})

test('a merged server export whose target is missing in the local prose still requires repair', async () => {
  const draft = { ...withExports(), 'doc-root': { ...exported['doc-root'], anchor: 'BBBBBBBBBBA' } }
  const { editor, writes } = await exportConflict(withExports(), draft, exported)
  editor.rebaseConflict()
  assert.deepEqual(editor.getSnapshot().draft?.body?.metadata, exported.metadata)
  assert.equal(await editor.save(), null)
  assert.match(editor.getSnapshot().problem, /輸出一覧/)
  assert.equal(writes.length, 0)
})

test('another conflict uses the draft as edited during refresh and requires a fresh choice', async () => {
  const { editor, api } = await exportConflict(exported, withExports(renamedA), withExports())
  editor.chooseExport(exportA.id, 'draft')
  editor.rebaseConflict()
  const next = { ...exportA, name: '更新中の編集' }
  api.write = async () => { throw new ReaderHttpError(409) }
  api.load = async () => {
    assert.equal(editor.getSnapshot().saving, true)
    editor.changeBody(withExports(next, exportB))
    return { entry: page, revision: '2', body: exported }
  }
  await editor.save()
  const state = editor.getSnapshot()
  assert.equal(state.saving, false)
  assert.equal(state.pending, false)
  assert.equal(state.exportConflicts.length, 1)
  assert.deepEqual(state.exportConflicts[0].draft, next)
  assert.equal(state.exportConflicts[0].choice, undefined)
  editor.rebaseConflict()
  assert.equal(editor.getSnapshot().conflict?.revision, '2')
  editor.chooseExport(exportA.id, 'latest')
  editor.rebaseConflict()
  assert.deepEqual(editor.getSnapshot().draft?.body, withExports(exportA, exportB))
})

test('independent additions cannot produce an over-limit draft that cannot be reopened', async () => {
  const full = Array.from({ length: 256 }, (_, index) => ({
    ...exportA, id: '01900123-4567-7000-8000-' + String(index + 100).padStart(12, '0'),
  }))
  const { editor } = await exportConflict(withExports(), exported, withExports(...full))
  editor.rebaseConflict()
  assert.match(editor.getSnapshot().problem, /256件/)
  assert.equal(editor.getSnapshot().conflict?.revision, '1')
  assert.deepEqual(editor.getSnapshot().draft?.body, exported)
  editor.changeBody(withExports())
  editor.rebaseConflict()
  assert.equal(editor.getSnapshot().dirty, false)
  assert.deepEqual(editor.getSnapshot().draft?.body, withExports(...full))
})

const report: EditableBody = {
  ...exported, schema_version: 12,
  'doc-root': { ...exported['doc-root'], children: [{
    type: 'table', header: { metadata: { key: 'report0000A' }, settings: {} },
    body: { rows: [{ type: 'table_row', key: 'Cell000029A', cols: [
      { type: 'function_cell', key: 'lookupRow0A', formula: { language_version: 2, source: 'sum(column(self, 1))' } },
      { type: 'function_cell', key: 'legacyRef0A', formula: { language_version: 1, source: '1 + 2' } },
    ] }] },
  }] },
}

test('undo during a v12 save keeps the version after recovery and replays exactly the submitted formulas', async () => {
  const { session, server, api, writes } = fixture()
  server.latest.body = exported
  const editor = session()
  await editor.open()
  const write = api.write
  const sent = Promise.withResolvers<EditorWrite>()
  const lost = Promise.withResolvers<SaveReceipt>()
  api.write = command => { sent.resolve(command); return lost.promise }
  editor.changeBody(report)
  const saving = editor.save()
  const request = await sent.promise
  assert.deepEqual(request.payload.body, report)
  editor.changeBody(exported)
  const undone = { ...exported, schema_version: 12 }
  assert.deepEqual(editor.getSnapshot().draft?.body, undone)
  assert.deepEqual(editor.bodyForEditing(), exported)
  lost.reject(new Error('offline'))
  await saving
  await editor.whenQuiet()
  api.findReceipt = async () => { throw new Error('unexpected migration') }
  api.write = write
  const resumed = session()
  await resumed.open()
  assert.equal(resumed.getSnapshot().pending, true)
  assert.deepEqual(resumed.bodyForEditing(), exported)
  await resumed.save()
  assert.deepEqual(writes[0], request)
  assert.deepEqual(resumed.getSnapshot().draft?.body, undone)
  assert.deepEqual(resumed.bodyForEditing(), undone)
  await resumed.save()
  assert.deepEqual(writes[1].payload.body, undone)
  resumed.changeBody(body('追記'))
  assert.deepEqual(resumed.getSnapshot().draft?.body, { ...body('追記'), schema_version: 12, metadata: exported.metadata })
})

test('v12 protects remote formulas from older prose but merges independent export edits in either direction', async () => {
  const old = { ...exported, 'doc-root': body('手元')['doc-root'] }
  const { editor, session } = await exportConflict(exported, old, report)
  await editor.whenQuiet()
  const recovered = session()
  await recovered.open()
  recovered.rebaseConflict()
  assert.match(recovered.getSnapshot().problem, /v12/)
  assert.deepEqual(recovered.getSnapshot().draft?.body, old)
  assert.deepEqual(recovered.getSnapshot().conflict?.body, report)
  for (const [local, remote] of [[withExports(renamedA), report], [report, withExports(renamedA)]]) {
    const { editor, writes } = await exportConflict(exported, local, remote)
    editor.rebaseConflict()
    await editor.save()
    assert.deepEqual(writes[0].payload.body, { ...report, metadata: withExports(renamedA).metadata })
  }
})

test('v12 rebase keeps formulas and the chosen conflicting export', async () => {
  const latest = withExports({ ...exportA, name: '最新' })
  const mine = { ...report, metadata: withExports(renamedA).metadata }
  const { editor, writes } = await exportConflict(exported, mine, latest)
  assert.equal(editor.getSnapshot().exportConflicts.length, 1)
  editor.chooseExport(exportA.id, 'latest')
  editor.rebaseConflict()
  await editor.save()
  assert.deepEqual(writes[0].payload.body, { ...report, metadata: latest.metadata })
})

test('unknown pending versions are preserved without receipt lookup, migration or replay', async () => {
  const { api, session, storage, writes } = fixture()
  const store = storage.handle('tab')
  let checks = 0
  api.findReceipt = async () => { checks++; return null }
  const old = legacyPending('update')
  const future = { ...body('新しい形式'), schema_version: 16 }
  Object.assign(old.pending.command.payload, { body: future })
  await store.write(update.sessionId, old.origin, old)
  const editor = session()
  await editor.open()
  assert.equal(editor.getSnapshot().phase, 'error')
  assert.deepEqual(await store.read(update.sessionId), old)
  const creation = preparePageCreation(parent.key, { title: '新規', id: '', short_summary: '', overview_markdown: '' })
  Object.assign(creation.command.payload, { body: future })
  const original = structuredClone(creation)
  await assert.rejects(submitPageCreation(store, creation, new AbortController().signal, api), PageCreationStorageError)
  assert.deepEqual(creation, original)
  assert.equal(checks, 0)
  assert.equal(writes.length, 0)
})

for (const reopen of [false, true]) {
  test(`a rejected v12 save cannot promote an undone v11 draft past conflict protection (reopen=${reopen})`, async () => {
    const { session, server, api, writes } = fixture()
    server.latest.body = exported
    let editor = session()
    await editor.open()
    const write = api.write
    const local = { ...exported, 'doc-root': body('手元')['doc-root'] }
    editor.changeBody(local)
    editor.changeBody(report)
    api.write = async () => {
      editor.changeBody(local)
      server.latest = { ...server.latest, revision: '1', body: report }
      if (reopen) throw new Error('offline')
      throw new ReaderHttpError(409)
    }
    await editor.save()
    if (reopen) {
      await editor.whenQuiet()
      editor = session()
      await editor.open()
      assert.equal(editor.getSnapshot().draft?.body?.schema_version, 12)
      api.write = async () => { throw new ReaderHttpError(409) }
      await editor.save()
    }
    api.write = write
    editor.rebaseConflict()
    await editor.save()
    assert.deepEqual(writes, [])
    assert.deepEqual(editor.getSnapshot().draft?.body, local)
    assert.deepEqual(editor.getSnapshot().conflict?.body, report)
    assert.match(editor.getSnapshot().problem, /v12/)
  })
}

test('undo to the saved v11 body stays clean when the first v12 write is rejected', async () => {
  const { session, server, api } = fixture()
  server.latest.body = exported
  const editor = session()
  await editor.open()
  editor.changeBody(report)
  api.write = async () => {
    editor.changeBody(exported)
    throw new ReaderHttpError(413)
  }
  await editor.save()
  assert.deepEqual(editor.getSnapshot().draft?.body, exported)
  assert.equal(editor.getSnapshot().dirty, false)
})

test('a pre-upgrade pending draft without undo history cannot erase newly introduced language 2 formulas', async () => {
  const { session, server, api, storage, writes } = fixture()
  server.latest.body = exported
  const editor = session()
  await editor.open()
  const local = structuredClone(report)
  local.schema_version = 11
  const table = local['doc-root'].children[0]
  assert.ok(table.type === 'table')
  table.body.rows[0].cols.shift() // The older, language 1 cell survives the undo.
  editor.changeBody(local)
  editor.changeBody(report)
  const write = api.write
  let sent: EditorWrite | undefined
  api.write = async request => {
    sent = request
    editor.changeBody(local)
    throw new Error('offline')
  }
  await editor.save()
  await editor.whenQuiet()
  const store = storage.handle('tab')
  const record = await store.read<{ origin: string; pending: { undoVersion?: number } }>(update.sessionId)
  assert.ok(record)
  delete record.pending.undoVersion // Stored by the web app before the fix.
  await store.write(update.sessionId, record.origin, record)
  server.latest = { ...server.latest, revision: '1', body: report }
  const recovered = session()
  await recovered.open()
  assert.equal(recovered.bodyForEditing()?.schema_version, 12)
  api.write = async request => {
    assert.deepEqual(request, sent)
    throw new ReaderHttpError(409)
  }
  await recovered.save()
  await recovered.whenQuiet()
  api.write = write
  const reopened = session()
  await reopened.open()
  reopened.rebaseConflict()
  await reopened.save()
  assert.deepEqual(writes, [])
  assert.match(reopened.getSnapshot().problem, /表関数.*v12/)
  assert.deepEqual(reopened.getSnapshot().draft?.body, { ...local, schema_version: 12 })
  assert.deepEqual(reopened.getSnapshot().conflict?.body, report)
})

test('a saved v12 base still allows intentionally replacing formulas, and a new local formula can be rebased', async () => {
  const plain = { ...exported, schema_version: 12 as const, 'doc-root': body('手元')['doc-root'] }
  const updated = { ...report, 'doc-root': { ...report['doc-root'], heading: body('更新')['doc-root'].heading } }
  for (const [base, draft] of [[report, plain], [exported, report]]) {
    const { editor, writes } = await exportConflict(base, draft, updated)
    editor.rebaseConflict()
    await editor.save()
    assert.deepEqual(writes[0].payload.body, draft)
  }
})

test('undo and redo of just the provisional version are durable even with identical cell contents', async () => {
  const { session, server, api } = fixture()
  server.latest.body = exported
  const editor = session()
  await editor.open()
  editor.changeBody(report)
  api.write = async () => { throw new Error('offline') }
  await editor.save()
  const promoted = { ...exported, schema_version: 12 as const }
  for (const value of [promoted, exported, promoted]) {
    editor.changeBody(value)
    await editor.whenQuiet()
    const recovered = session()
    await recovered.open()
    assert.deepEqual(recovered.bodyForEditing(), value)
    assert.deepEqual(recovered.getSnapshot().draft?.body, promoted)
  }
})

test('a corrupt undo version never reaches the editor or replaces a pending request', async () => {
  const { session, server, storage, api, writes } = fixture()
  server.latest.body = exported
  const editor = session()
  await editor.open()
  editor.changeBody(report)
  api.write = async () => {
    editor.changeBody(exported)
    throw new Error('offline')
  }
  await editor.save()
  await editor.whenQuiet()
  const store = storage.handle('tab')
  const record = await store.read<{ origin: string; pending: { undoVersion: number } }>(update.sessionId)
  assert.equal(record?.pending.undoVersion, 11)
  for (const version of [9, 12, 13]) {
    record.pending.undoVersion = version
    await store.write(update.sessionId, record.origin, record)
    const restored = session()
    await restored.open()
    assert.equal(restored.getSnapshot().phase, 'error')
    assert.equal(restored.bodyForEditing(), null)
    assert.deepEqual(await store.read(update.sessionId), record)
  }
  assert.deepEqual(writes, [])
})

test('redoing the formulas while saving cancels the provisional undo version', async () => {
  const { session, server, api, writes } = fixture()
  server.latest.body = exported
  const editor = session()
  await editor.open()
  const write = api.write
  editor.changeBody(report)
  api.write = async () => {
    editor.changeBody(exported)
    editor.changeBody(report)
    throw new ReaderHttpError(413)
  }
  await editor.save()
  assert.deepEqual(editor.getSnapshot().draft?.body, report)
  api.write = write
  await editor.save()
  assert.deepEqual(writes[0].payload.body, report)
  editor.changeBody(exported)
  assert.equal(editor.getSnapshot().draft?.body?.schema_version, 12)
})

const retrieval: EditableBody = {
  ...exported, schema_version: 13,
  'doc-root': { ...exported['doc-root'], children: [{
    type: 'paragraph', key: 'AAAAAAAAAAE', children: [{
      type: 'inline_reference', key: 'AAAAAAAAAAI', ref: {
        kind: 'retrieve', document: exportB.id, basis: 'a'.repeat(64), target: {
          kind: 'range', parent: 'AAAAAAAAAAM', start: { key: 'AAAAAAAAAAQ', offset: 0 },
          end: { key: 'AAAAAAAAAAQ', offset: 1 },
        },
      },
    }],
  }] },
}

test('a pending v13 retrieval replays its exact basis and request ID after undo and recovery', async () => {
  const { session, server, api, writes } = fixture()
  server.latest.body = report
  const editor = session()
  await editor.open()
  const write = api.write
  let lost: EditorWrite | undefined
  api.write = async command => { lost = structuredClone(command); throw new Error('offline') }
  editor.changeBody(retrieval)
  await editor.save()
  assert.deepEqual(lost?.payload.body, retrieval)
  editor.changeBody(report)
  await editor.whenQuiet()
  api.findReceipt = async () => { throw new Error('unexpected migration') }
  api.write = write
  const resumed = session()
  await resumed.open()
  assert.deepEqual(resumed.bodyForEditing(), report)
  assert.equal(resumed.getSnapshot().draft?.body?.schema_version, 13)
  await resumed.save()
  assert.deepEqual(writes[0], lost)
  await resumed.save()
  assert.deepEqual(writes[1].payload.body, { ...report, schema_version: 13 })
})

test('a lost partial export survives inherited metadata, recovery and repair without downgrading', async () => {
  const { session, server, writes } = fixture()
  server.latest.body = exported
  const editor = session()
  await editor.open()
  const partial = { ...exportA, target: { kind: 'range' as const, parent: 'AAAAAAAAAAE',
    start: { key: 'AAAAAAAAAAI', offset: 0 }, end: { key: 'AAAAAAAAAAI', offset: 1 } } }
  editor.changeBody({ ...retrieval, metadata: { exports: [partial] } })
  editor.changeBody(body('範囲を削除'))
  await editor.whenQuiet()
  const resumed = session()
  await resumed.open()
  const broken: EditableBody = { ...body('範囲を削除'), schema_version: 13, metadata: { ...exported.metadata, exports: [partial] } }
  assert.deepEqual(resumed.getSnapshot().draft?.body, broken)
  assert.equal(await resumed.save(), null)
  assert.match(resumed.getSnapshot().problem, /輸出一覧/)
  assert.equal(writes.length, 0)
  resumed.changeBody({ ...broken, metadata: { exports: [] } })
  await resumed.save()
  assert.deepEqual(writes[0].payload.body, { ...broken, metadata: { ...exported.metadata, exports: [] } })
})

test('older prose cannot replace v13 references, but independent export changes can merge', async () => {
  const old = { ...report, 'doc-root': body('変更')['doc-root'] }
  const { editor } = await exportConflict(report, old, retrieval)
  editor.rebaseConflict()
  assert.match(editor.getSnapshot().problem, /v13/)
  assert.deepEqual(editor.getSnapshot().conflict?.body, retrieval)
  const rename = { ...report, metadata: withExports(renamedA).metadata }
  const merged = await exportConflict(report, rename, retrieval)
  merged.editor.rebaseConflict()
  await merged.editor.save()
  assert.deepEqual(merged.writes[0].payload.body, { ...retrieval, metadata: rename.metadata })
})

function namedOutputs(): EditableBody {
  const saved: EditableBody = JSON.parse(readFileSync(
    new URL('../../crates/ssdf/tests/fixtures/body-functions.json', import.meta.url), 'utf8'))
  saved.metadata = { exports: [
    { ...exportB, target: { kind: 'result', region: 'region0001A', output: 'output0002A' } },
  ] }
  return saved
}

test('a reopened v13 draft cannot overwrite new v14 functions, a metadata-only edit preserves the new result export', async () => {
  const latest = namedOutputs()
  const heading = { ...exportA, target: { kind: 'heading' as const, key: retrieval['doc-root'].anchor } }
  const base = { ...retrieval, metadata: { exports: [heading] } }
  const withBoth = { ...latest, metadata: { exports: [heading, ...latest.metadata!.exports!] } }
  const draft = { ...base, 'doc-root': body('編集中')['doc-root'] }
  const { editor, session } = await exportConflict(base, draft, withBoth)
  await editor.whenQuiet()
  const resumed = session()
  await resumed.open()
  resumed.rebaseConflict()
  assert.match(resumed.getSnapshot().problem, /v14/)
  assert.deepEqual(resumed.getSnapshot().conflict?.body, withBoth)
  assert.deepEqual(resumed.getSnapshot().draft?.body, draft)

  const merged = await exportConflict(base, { ...base, metadata: { exports: [] } }, withBoth)
  merged.editor.rebaseConflict()
  assert.deepEqual(merged.editor.getSnapshot().draft?.body, latest)
  assert.equal(merged.editor.getSnapshot().conflict, null)
  await merged.editor.save()
  assert.deepEqual(merged.writes[0].payload.body, latest)
})

test('undo during an interrupted v14 write replays the named outputs once and keeps the version for the next save', async () => {
  const { session, server, api, writes } = fixture()
  server.latest.body = retrieval
  const editor = session()
  await editor.open()
  const write = api.write
  let sent: EditorWrite | undefined
  api.write = async command => { sent = structuredClone(command); throw new Error('offline') }
  const saved = namedOutputs()
  editor.changeBody(saved)
  await editor.save()
  assert.deepEqual(sent?.payload.body, {
    ...saved, metadata: { ...saved.metadata, links: retrieval.metadata!.links },
  })
  editor.changeBody(retrieval)
  await editor.whenQuiet()
  api.write = write
  const resumed = session()
  await resumed.open()
  assert.deepEqual(resumed.bodyForEditing(), retrieval)
  await resumed.save()
  assert.deepEqual(writes[0], sent)
  await resumed.save()
  assert.deepEqual(writes[1].payload.body, { ...retrieval, schema_version: 14 })
})

test('a pending v15 input change replays the exact selector without reviving it in the edited draft', async () => {
  const { session, server, api, writes } = fixture()
  const original: EditableBody = JSON.parse(readFileSync(
    new URL('../../crates/ssdf/tests/fixtures/direct-inputs.json', import.meta.url), 'utf8'))
  server.latest.body = original
  const editor = session()
  await editor.open()
  const changed = structuredClone(original)
  const table = changed['doc-root'].children[1]
  assert.equal(table.type, 'table')
  const cell = table.body.rows[0].cols[0]
  assert.equal(cell.type, 'function_cell')
  const line = retrieval['doc-root'].children[0]
  assert.equal(line.type, 'paragraph')
  const range = line.children[0]
  assert.equal(range.type, 'inline_reference')
  cell.formula.input = range.ref
  const write = api.write
  let sent: EditorWrite | undefined
  api.write = async command => { sent = structuredClone(command); throw new Error('offline') }
  editor.changeBody(changed)
  await editor.save()
  assert.deepEqual(sent?.payload.body, changed)
  editor.changeBody(original)
  await editor.whenQuiet()
  api.write = write
  const resumed = session()
  await resumed.open()
  assert.deepEqual(resumed.bodyForEditing(), original)
  await resumed.save()
  assert.deepEqual(writes[0], sent)
  assert.deepEqual(resumed.bodyForEditing(), original)
  await resumed.save()
  assert.deepEqual(writes[1].payload.body, original)
  assert.equal(resumed.getSnapshot().dirty, false)
})
