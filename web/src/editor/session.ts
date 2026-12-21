import { invalidExports } from './referenceTargets.ts'
import { encodeBase64Url } from '../auth/encoding.ts'
import { creationDescriptions, emptyDescriptions, type DescriptionInput } from '../descriptions.ts'
import { containsFormulas } from '../functions/values.ts'
import { ReaderHttpError } from '../reader/api.ts'
import { currentBody, legacyRequest, writableVersion } from '../migration/bodyVersion.ts'
import { hasAnchor } from '../reader/linkService.ts'
import type { EditableBody, EditSnapshot, EditorTarget, Entry, SaveReceipt } from '../reader/types.ts'
import type { DocumentExport } from '../references/types.ts'
import { openDraftStore, type DraftStore } from './draftStore.ts'
import { createEditorApi, EditorInputError, type EditorApi, type EditorWrite } from './editorApi.ts'
import { onEditorTabClosed } from './tabLifetime.ts'

export interface EditorDraft extends DescriptionInput {
  mode: EditorTarget['mode']
  entry: Entry
  title: string
  id: string
  body: EditableBody | null
  tags?: Entry[]
}

interface ExportConflict {
  id: string
  draft: DocumentExport | undefined
  latest: DocumentExport | undefined
  choice?: 'draft' | 'latest'
}

export interface EditorState {
  draft: EditorDraft | null
  phase: 'loading' | 'ready' | 'error'
  saving: boolean
  pending: boolean
  problem: string
  local: 'idle' | 'writing' | 'saved' | 'unavailable'
  conflict: EditSnapshot | null
  exportConflicts: ExportConflict[]
  candidates: { candidateId: string; sessionId: string; updatedAt: number }[]
  generation: number
  dirty: boolean
  revision: string | null
  recoveredReceipt: SaveReceipt | null
}

interface PendingSave<Draft = EditorDraft> {
  command: EditorWrite
  submitted: Draft
  // An undo can predate the first v12 write. Keep its original version
  // alongside the pending request in case the server rejects that write.
  undoVersion?: EditableBody['schema_version']
}

type StoredDraft = Omit<EditorDraft, keyof DescriptionInput> & Partial<DescriptionInput>

interface StoredSession {
  version: 1 | 2
  origin: string
  base: StoredDraft
  revision: string | null
  draft: StoredDraft
  pending: PendingSave<StoredDraft> | null
}

/** タブの作成先がまだ親を指す場合にだけ、確定済みの子のキーを残す。 */
interface CreatedPage {
  version: 1
  origin: string
  childKey: string
}
type StoredRecord = StoredSession | CreatedPage

interface Dependencies {
  api: EditorApi
  validateDraft?: (body: EditableBody) => Promise<EditableBody>
  openStore: (owner: string) => Promise<DraftStore>
}

const pendingMessage = '保存結果を確認できません。同じ保存要求を再送して結果を確認してください。'
const conflictMessage = '他の編集で文書が更新されました。最新の版と下書きのどちらを使うか選択してください。'

function initialState(): EditorState {
  return {
    draft: null, phase: 'loading', saving: false, pending: false, problem: '', local: 'idle',
    conflict: null, exportConflicts: [], candidates: [], generation: 0, dirty: false, revision: null, recoveredReceipt: null,
  }
}

export function newBody(): EditableBody {
  const key = () => encodeBase64Url(crypto.getRandomValues(new Uint8Array(8)))
  return {
    schema_version: 10,
    'doc-root': {
      type: 'section', anchor: key(), heading: { level: 1, title: '本文' },
      children: [{ type: 'paragraph', key: key(), children: [] }],
    },
  }
}

function fromSnapshot(snapshot: EditSnapshot): EditorDraft {
  return {
    mode: 'update', entry: snapshot.entry, title: snapshot.entry.title, id: snapshot.entry.id ?? '',
    body: snapshot.body && currentBody(snapshot.body),
    short_summary: snapshot.short_summary ?? '', overview_markdown: snapshot.overview_markdown ?? '',
    tags: normalizedTags(snapshot.tags),
  }
}

function targetKey(value: Pick<EditorTarget, 'mode' | 'entry'>) {
  return value.mode + ':' + value.entry.key
}

export function createPageCommand(parent_key: string, title: string, id: string, body: EditableBody,
  description: DescriptionInput): Extract<EditorWrite, { mode: 'create' }> {
  return { mode: 'create', payload: {
    parent_key, request_id: crypto.randomUUID(), id: id.trim() || null, title, body: currentBody(body), ...creationDescriptions(description),
  } }
}

// MessagePack と JS でプロパティの順番が異なっても、同じ木への Undo は保存済みとして扱う。
function equal(left: unknown, right: unknown): boolean {
  if (left === right) return true
  if (!left || !right || typeof left !== 'object' || typeof right !== 'object') return false
  if (Array.isArray(left) || Array.isArray(right)) {
    return Array.isArray(left) && Array.isArray(right) && left.length === right.length
      && left.every((value, index) => equal(value, right[index]))
  }
  const other = right as Record<string, unknown>
  const keys = Object.keys(left)
  return keys.length === Object.keys(other).length
    && Object.entries(left).every(([key, value]) => Object.hasOwn(other, key) && equal(value, other[key]))
}

function changed(draft: StoredDraft, base: StoredDraft, includeDescriptions = true) {
  return draft.title !== base.title || draft.id !== base.id || !equal(draft.body, base.body)
    || Object.keys(tagChanges(draft.tags, base.tags)).length > 0
    || (includeDescriptions && ((draft.short_summary ?? '') !== (base.short_summary ?? '')
      || (draft.overview_markdown ?? '') !== (base.overview_markdown ?? '')))
}

function afterSave(body: EditableBody, saved?: EditableBody | null): EditableBody {
  return saved && saved.schema_version > body.schema_version ? { ...body, schema_version: saved.schema_version } : body
}

// The in-flight version is a floor for a potential follow-up write, not
// the version to put in the undo history when re-opening the editor.
function authoredBody(body: EditableBody, pending: PendingSave<StoredDraft> | null): EditableBody {
  const version = pending?.undoVersion
  if (version === undefined) return body
  if (!writableVersion(version) || version >= body.schema_version ||
      body.schema_version !== pending?.submitted.body?.schema_version) {
    throw new RangeError('Invalid pending draft version')
  }
  return { ...body, schema_version: version }
}

// Apply only local changes to the server's ordered list. An absent ID means removal.
function mergeExports(draft: EditableBody | null, base: EditableBody | null, latest: EditableBody | null,
  previous: ExportConflict[]) {
  const conflicts: ExportConflict[] = []
  // Omission inherits the saved definitions. Only an explicit list can remove an ID.
  if (!draft?.metadata?.exports) return { exports: latest?.metadata?.exports, conflicts }
  const original = new Map(base?.metadata?.exports?.map(item => [item.id, item]))
  const local = new Map(draft.metadata.exports.map(item => [item.id, item]))
  const merged = new Map(latest?.metadata?.exports?.map(item => [item.id, item]))
  const choices = new Map(previous.map(item => [item.id, item]))
  for (const id of new Set([...original.keys(), ...local.keys()])) {
    const before = original.get(id), mine = local.get(id), theirs = merged.get(id)
    if (equal(mine, before) || equal(mine, theirs)) continue
    if (!equal(theirs, before)) {
      const prior = choices.get(id)
      const choice = prior && equal(prior.draft, mine) && equal(prior.latest, theirs) ? prior.choice : undefined
      conflicts.push({ id, draft: mine, latest: theirs, choice })
      if (choice !== 'draft') continue
    }
    if (mine) merged.set(id, mine)
    else merged.delete(id)
  }
  // A cleared list must stay explicit when the server still has definitions.
  const exports = merged.size || latest?.metadata?.exports ? [...merged.values()] : undefined
  return { exports, conflicts }
}

function rebaseBody(draft: EditableBody | null, base: EditableBody | null, latest: EditableBody | null,
  exports: DocumentExport[] | undefined): EditableBody | null {
  if (!draft || equal(draft, base)) return latest
  const root = equal(draft['doc-root'], base?.['doc-root']) && latest ? latest['doc-root'] : draft['doc-root']
  const links = equal(draft.metadata?.links, base?.metadata?.links) ? latest?.metadata?.links : draft.metadata?.links
  const metadata = { ...(links && { links }), ...(exports && { exports }) }
  return { schema_version: afterSave(draft, latest).schema_version, 'doc-root': root,
    ...(Object.keys(metadata).length > 0 && { metadata }) }
}

function normalizedTags(tags: Entry[] = []): Entry[] {
  return [...new Map(tags.map(tag => [tag.key, tag])).values()]
}

/** Membership is keyed by UUID; ordering and refreshed tag metadata are not edits. */
function tagChanges(tags: Entry[] = [], base: Entry[] = []): Record<string, boolean> {
  const assigned = new Set(tags.map(tag => tag.key))
  const previous = new Set(base.map(tag => tag.key))
  return Object.fromEntries([...new Set([...previous, ...assigned])]
    .filter(key => assigned.has(key) !== previous.has(key)).map(key => [key, assigned.has(key)]))
}

function mergeTags(tags: Entry[] | undefined, base: Entry[] | undefined, latest: Entry[] = []): Entry[] {
  const merged = new Map(latest.map(tag => [tag.key, tag]))
  const local = new Map(tags?.map(tag => [tag.key, tag]))
  for (const [key, assigned] of Object.entries(tagChanges(tags, base))) {
    if (assigned) merged.set(key, merged.get(key) ?? local.get(key)!)
    else merged.delete(key)
  }
  return [...merged.values()]
}

// 旧版で送っていないフィールドは付け足さず、再送の要求IDと内容を保つ。
function replayCommand(command: EditorWrite, version: StoredSession['version']): EditorWrite {
  const { request_id, title, body, short_summary, overview_markdown } = command.payload
  const description: Partial<DescriptionInput> = {}
  if (version === 2) {
    if (short_summary !== undefined) description.short_summary = short_summary
    if (overview_markdown !== undefined) description.overview_markdown = overview_markdown
  }
  if (command.mode === 'create') {
    const { parent_key, id, title, body } = command.payload
    return { mode: 'create', payload: { parent_key, request_id, id, title, body, ...description } }
  }
  const payload: Extract<EditorWrite, { mode: 'update' }>['payload'] = {
    request_id, base_revision: command.payload.base_revision, ...description,
  }
  if (title !== undefined) payload.title = title
  if (body !== undefined) payload.body = body
  if (version === 2 && command.payload.tag_changes && Object.keys(command.payload.tag_changes).length) {
    payload.tag_changes = { ...command.payload.tag_changes }
  }
  return { mode: 'update', key: command.key, payload }
}

class DraftRecoveryError extends Error {}

// Current bodies never need the legacy table converter.
export async function restoreStoredBody(body: EditableBody) {
  if (writableVersion(body.schema_version)) return body
  const { needsSsdfV9Upgrade, upgradeSsdfV9 } = await import('../migration/ssdfV9.ts')
  return needsSsdfV9Upgrade(body) ? upgradeSsdfV9(body) : body
}

async function prepareStored(record: StoredSession, services: Dependencies, signal: AbortSignal) {
  // Inspect the durable record before modifying storage. A failed receipt
  // lookup must never turn an uncertain create into a second create.
  const pending = record.pending
  try {
    const sent = pending?.command.payload.body
    const migrated = [record.base.body, record.draft.body, pending?.submitted.body, sent]
      .some(body => body != null && !writableVersion(body.schema_version))
    const oldRequest = pending && sent != null && legacyRequest(sent.schema_version)
    const receipt = oldRequest ? await services.api.findReceipt(pending.command, signal) : null
    const latest = receipt && await services.api.load(receipt.entry.key, signal)
    signal.throwIfAborted()
    async function upgrade(draft: StoredDraft, inFlight: StoredSession['pending'] = null) {
      if (draft.body === null) return draft
      const body = await restoreStoredBody(authoredBody(draft.body, inFlight))
      const validated = services.validateDraft ? await services.validateDraft(body) : body
      return { ...draft, body: afterSave(currentBody(validated), inFlight?.undoVersion ? draft.body : null) }
    }
    if (sent && writableVersion(sent.schema_version)) await services.validateDraft?.(sent)
    const [base, draft, submitted] = await Promise.all([
      upgrade(record.base), upgrade(record.draft, pending), pending && upgrade(pending.submitted),
    ])
    signal.throwIfAborted()
    return {
      record: { ...record, base, draft, pending: pending && submitted && (!oldRequest || receipt) ? { ...pending, submitted } : null },
      migrated, receipt, latest,
    }
  } catch (error) {
    signal.throwIfAborted()
    throw new DraftRecoveryError('旧下書きの変換または保存結果の確認ができません。元の下書きはこの端末に残っています。', { cause: error })
  }
}

function belongsTo(record: StoredRecord | null, target: Pick<EditorTarget, 'mode' | 'entry'>): record is StoredSession {
  if (!record || ![1, 2].includes(record.version) || !('draft' in record) || !record.base?.entry || !record.draft?.entry) return false
  if (record.draft.mode === target.mode) return record.draft.entry.key === target.entry.key
  return target.mode === 'create' && record.draft.mode === 'update'
    && record.origin === targetKey(target) && record.draft.entry.kind === 'page'
    && record.draft.entry.workshop === target.entry.workshop && record.base.entry.key === record.draft.entry.key
}

async function draftCandidates(store: DraftStore, target: Pick<EditorTarget, 'mode' | 'entry'>) {
  const rows = await store.candidates<StoredSession>(targetKey(target))
  return rows.filter(({ value }) => belongsTo(value, target)
    && (value.pending || changed(value.draft, value.base, value.version === 2)))
}

function loadError(error: unknown) {
  if (error instanceof DraftRecoveryError) return error.message
  if (error instanceof ReaderHttpError && [401, 403, 404].includes(error.status)) {
    return 'この文書を編集する権限がないか、文書が見つかりません。'
  }
  return '編集用の文書を取得できませんでした。再読み込みしてください。'
}

export class EditorSession {
  private state = initialState()
  private readonly listeners = new Set<() => void>()
  private readonly abort = new AbortController()
  private readonly owner: string
  private readonly target: EditorTarget
  private readonly services: Dependencies
  private store: DraftStore | null = null
  private opening: Promise<void> | null = null
  private base: EditorDraft | null = null
  private origin: string
  private pendingSave: PendingSave | null = null
  private latest: EditSnapshot | null = null
  private disk = Promise.resolve(false)
  private readonly operations = new Set<Promise<unknown>>()
  private sequence = 0

  constructor(owner: string, target: EditorTarget, services: Dependencies) {
    this.owner = owner
    this.target = target
    this.origin = targetKey(target)
    this.services = services
  }

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => { this.listeners.delete(listener) }
  }
  getSnapshot = () => this.state

  bodyForEditing() {
    const body = this.state.draft?.body
    return body ? authoredBody(body, this.pendingSave) : null
  }

  savedHeadingEntry(anchor: string): Entry | null {
    const draft = this.state.draft
    const latest = this.latest
    if (draft?.mode !== 'update' || latest?.entry.key !== draft.entry.key) return null
    return hasAnchor(latest.body, anchor, 'section') ? latest.entry : null
  }

  private track<T>(work: Promise<T>): Promise<T> {
    this.operations.add(work)
    const finished = () => { this.operations.delete(work) }
    void work.then(finished, finished)
    return work
  }

  /** 読み込みや POST の応答から追加された端末への書き込みも待つ。 */
  async whenQuiet() {
    for (;;) {
      const disk = this.disk
      await Promise.allSettled([disk, ...this.operations])
      if (disk === this.disk && !this.operations.size) return
    }
  }

  private publish(fields: Partial<EditorState>) {
    if (this.abort.signal.aborted) return
    const next = { ...this.state, ...fields }
    const exportsChanged = next.draft?.body?.metadata?.exports !== this.state.draft?.body?.metadata?.exports
    if ('conflict' in fields || (next.conflict && exportsChanged)) {
      const previous = 'conflict' in fields ? [] : this.state.exportConflicts
      next.exportConflicts = next.conflict && next.draft && this.base
        ? mergeExports(next.draft.body, this.base.body, next.conflict.body, previous).conflicts
        : []
    }
    this.state = next
    for (const notify of this.listeners) notify()
  }

  dispose() {
    this.abort.abort()
    this.base = null
    this.pendingSave = null
    this.latest = null
    this.store = null
    this.state = { ...initialState(), phase: 'error', problem: 'この利用者の編集セッションは終了しました。' }
    for (const notify of this.listeners) notify()
    this.listeners.clear()
  }

  open = (): Promise<void> => {
    if (this.state.phase === 'ready' || this.abort.signal.aborted) return Promise.resolve()
    if (!this.opening) {
      const draft = this.state.draft
      const load = draft ? this.refreshConflict(draft.entry.key) : this.initialize()
      this.opening = this.track(load.catch(error => {
        this.publish({ phase: 'error', problem: loadError(error) })
      }).finally(() => { this.opening = null }))
    }
    return this.opening
  }

  private async initialize() {
    this.publish({ phase: 'loading', problem: '' })
    let stored: StoredRecord | null = null
    try {
      const store = await this.services.openStore(this.owner)
      this.abort.signal.throwIfAborted()
      this.store = store
      stored = await store.read<StoredRecord>(this.target.sessionId)
    } catch {
      this.publish({ local: 'unavailable' })
    }
    this.abort.signal.throwIfAborted()
    const record = belongsTo(stored, this.target) ? stored : null
    // 新規作成が確定した直後にタブが終了していれば、親を示すタブから子の編集を再開する。
    const target = record?.draft ?? this.target
    const signal = this.abort.signal
    let parent: Entry | undefined
    const created = stored?.version === 1 && 'childKey' in stored && this.target.mode === 'create'
      && stored.origin === targetKey(this.target) ? stored.childKey : null
    if (target.mode === 'update' || created) {
      const snapshot = await this.services.api.load(created ?? target.entry.key, signal)
      signal.throwIfAborted()
      if (created && (snapshot.entry.key !== created || snapshot.entry.kind !== 'page'
        || snapshot.entry.workshop !== this.target.entry.workshop)) throw new Error('Unexpected created Page')
      this.latest = snapshot
    } else {
      parent = await this.services.api.parent(target.entry.key, signal)
    }
    signal.throwIfAborted()
    if (record) {
      const restored = await prepareStored(record, this.services, signal)
      signal.throwIfAborted()
      this.adoptPrepared(restored, parent)
      if (restored.migrated || record.version === 1) await this.persist()
    } else {
      const draft: EditorDraft = parent
        ? { mode: 'create', entry: parent, title: '', id: '', body: newBody(), tags: [], ...emptyDescriptions }
        : fromSnapshot(this.latest!)
      this.base = draft
      this.publish({ draft, phase: 'ready', revision: this.latest?.revision ?? null })
    }
    if (this.target.mode === 'create' && this.latest) {
      this.publish({ recoveredReceipt: { entry: this.latest.entry, revision: this.latest.revision } })
    }
    await this.listCandidates()
  }

  private adoptPrepared(restored: Awaited<ReturnType<typeof prepareStored>>, parent?: Entry) {
    if (restored.latest) this.latest = restored.latest
    this.adopt(restored.record, parent)
    if (restored.receipt && this.pendingSave) {
      this.accept(restored.receipt, this.pendingSave)
      if (this.target.mode === 'create') this.publish({ recoveredReceipt: restored.receipt })
    }
  }

  /** 文書の版だけでは送信済みの要求を特定できないため、保留中の要求は自身の応答で確定する。 */
  private adopt(record: StoredSession, parent?: Entry) {
    this.origin = record.origin
    // 移動は本文の編集版を進めない。復元した下書きにも現在の親を使う。
    const latest = this.latest
    function restoreDraft(stored: StoredDraft): EditorDraft {
      const current = latest?.entry.key === stored.entry.key ? latest : null
      // V1 には編集前の概要がないため、同じ文書の現在値を両方に引き継ぐ。
      const descriptions = record.version === 1 ? current : stored
      const entry = current?.entry ?? (parent?.key === stored.entry.key ? parent : stored.entry)
      return {
        mode: stored.mode, entry, title: stored.title, id: stored.id, body: stored.body,
        short_summary: descriptions?.short_summary ?? '', overview_markdown: descriptions?.overview_markdown ?? '',
        // Older drafts did not observe membership, so do not turn current tags into removals.
        tags: normalizedTags(stored.tags ?? (stored.mode === 'update' ? current?.tags : undefined)),
      }
    }
    const draft = restoreDraft(record.draft)
    this.base = restoreDraft(record.base)
    this.pendingSave = record.pending && {
      command: replayCommand(record.pending.command, record.version), submitted: restoreDraft(record.pending.submitted),
      undoVersion: record.pending.undoVersion,
    }
    const dirty = changed(draft, this.base)
    const newer = this.latest && this.latest.revision !== record.revision ? this.latest : null
    if (!record.pending && newer && !dirty) {
      this.replaceWith(newer)
      return
    }
    const conflict = record.pending ? null : newer
    this.publish({
      draft, phase: 'ready', revision: record.revision, dirty, pending: !!record.pending, conflict,
      local: 'saved', problem: record.pending ? pendingMessage : conflict ? conflictMessage : '',
      generation: this.state.generation + 1,
    })
  }

  private async readCandidates(draft: EditorDraft) {
    if (!this.store) return []
    const rows = await draftCandidates(this.store, draft)
    return rows.filter(row => !(row.local && row.sessionId === this.target.sessionId))
  }

  private async listCandidates() {
    const draft = this.state.draft
    if (!draft) return
    try {
      const rows = await this.readCandidates(draft)
      if (this.state.draft && targetKey(this.state.draft) === targetKey(draft)) {
        this.publish({ candidates: rows.map(({ candidateId, sessionId, updatedAt }) => ({ candidateId, sessionId, updatedAt })) })
      }
    } catch {
      this.publish({ local: 'unavailable' })
    }
  }

  restoreCandidate = (id: string) => this.track(this.restore(id))

  private async restore(id: string) {
    const draft = this.state.draft
    if (!draft || this.state.saving || this.pendingSave) return
    try {
      const row = (await this.readCandidates(draft)).find(candidate => candidate.candidateId === id)
      if (!row) {
        this.publish({ problem: '選んだ下書きが見つかりません。' })
        await this.listCandidates()
        return
      }
      let snapshot: EditSnapshot | null = null
      let parent: Entry | undefined
      if (draft.mode === 'update') snapshot = await this.services.api.load(draft.entry.key, this.abort.signal)
      else parent = await this.services.api.parent(draft.entry.key, this.abort.signal)
      const restored = await prepareStored(row.value, this.services, this.abort.signal)
      this.abort.signal.throwIfAborted()
      if (this.state.draft !== draft || this.state.saving || this.pendingSave) return
      this.latest = snapshot
      this.adoptPrepared(restored, parent)
      await this.persist()
    } catch (error) {
      this.publish({ problem: loadError(error) })
    }
  }

  private update(fields: Partial<Pick<EditorDraft, 'title' | 'body' | 'id' | 'tags'> & DescriptionInput>,
    pendingChanged = false) {
    if (!this.state.draft || !this.base || this.abort.signal.aborted) return
    const draft = { ...this.state.draft, ...fields }
    if (!pendingChanged && !changed(draft, this.state.draft)) return
    const preserveProblem = this.pendingSave || this.state.conflict || this.state.phase === 'error'
    this.publish({ draft, dirty: changed(draft, this.base), problem: preserveProblem ? this.state.problem : '' })
    void this.persist()
  }

  changeTitle = (title: string) => this.update({ title })
  changeShortSummary = (short_summary: string) => this.update({ short_summary })
  changeOverview = (overview_markdown: string) => this.update({ overview_markdown })
  descriptionChanged(field: keyof DescriptionInput) {
    return this.state.draft?.[field] !== this.base?.[field]
  }
  changeBody = (body: EditableBody, undoFirstExport = false) => {
    // Omission inherits each field independently. A history step can predate
    // the first export, even while the request containing it is in flight.
    const saved = this.pendingSave?.submitted.body ?? this.base?.body
    const previous = this.state.draft?.body?.metadata
    const links = body.metadata?.links ?? previous?.links
    const exports = undoFirstExport ? (saved?.metadata?.exports ? [] : undefined)
      : body.metadata?.exports ?? previous?.exports
    let next = afterSave(currentBody(body), this.base?.body)
    if (links || exports) {
      next = { ...next, schema_version: exports && next.schema_version < 11 ? 11 : next.schema_version,
        metadata: { ...(links && { links }), ...(exports && { exports }) } }
    }
    // Two history entries may have the same contents and only differ in
    // version. The in-flight floor hides that difference from changed().
    const previousUndo = this.pendingSave?.undoVersion
    if (this.pendingSave) {
      const undoVersion = saved && next.schema_version < saved.schema_version ? next.schema_version : undefined
      if (undoVersion !== previousUndo) this.pendingSave = { ...this.pendingSave, undoVersion }
    }
    this.update({ body: afterSave(next, saved) }, previousUndo !== this.pendingSave?.undoVersion)
  }
  changeTag = (tag: Entry, assigned: boolean) => {
    const draft = this.state.draft
    if (!draft || draft.mode !== 'update' || draft.entry.kind === 'tag' || tag.kind !== 'tag') return
    const tags = new Map(draft.tags?.map(current => [current.key, current]))
    if (assigned) tags.set(tag.key, tag)
    else tags.delete(tag.key)
    this.update({ tags: [...tags.values()] })
  }
  changeId = (id: string) => {
    if (this.state.draft?.mode === 'create' && !this.pendingSave) this.update({ id })
  }
  addBody = () => {
    if (this.state.draft?.body === null) this.update({ body: newBody() })
  }

  // 入力の連続書き込みはまとめる。POSTする要求だけは、後続の入力に追い越される前に記録する。
  private persist(required = false): Promise<boolean> {
    const { draft, dirty, revision } = this.state
    const store = this.store
    if (!draft || !this.base || !store || this.abort.signal.aborted) return Promise.resolve(false)
    const record: StoredSession = { version: 2, draft, origin: this.origin, base: this.base, revision, pending: this.pendingSave }
    const promoted = this.target.mode === 'create' && draft.mode === 'update'
    const sequence = ++this.sequence
    this.publish({ local: 'writing' })
    this.disk = this.disk.then(async () => {
      if (this.abort.signal.aborted || (!required && sequence !== this.sequence)) return false
      try {
        if (dirty || record.pending) await store.write(this.target.sessionId, targetKey(draft), record)
        else if (promoted) await store.write<CreatedPage>(this.target.sessionId, targetKey(draft),
          { version: 1, origin: this.origin, childKey: draft.entry.key })
        else await store.remove(this.target.sessionId)
        if (sequence === this.sequence) this.publish({ local: dirty || record.pending ? 'saved' : 'idle' })
        return true
      } catch {
        this.publish({ local: 'unavailable' })
        return false
      }
    })
    return this.disk
  }

  private prepare(draft: EditorDraft): PendingSave {
    if (draft.body && invalidExports(draft.body).length) {
      throw new EditorInputError('「参照」→「輸出一覧」で消えた範囲を再指定するか、輸出を解除してください。')
    }
    if (draft.body && this.base?.body && draft.body.schema_version < this.base.body.schema_version) {
      throw new EditorInputError(`以前の形式の本文で v${this.base.body.schema_version} の本文を上書きできません。`)
    }
    if (!draft.title.trim()) throw new EditorInputError('タイトルを入力してください。')
    if (draft.mode === 'create') {
      if (!draft.body) throw new EditorInputError('本文を追加してください。')
      return { submitted: draft, command: createPageCommand(draft.entry.key, draft.title, draft.id, draft.body, draft) }
    }
    const payload: Extract<EditorWrite, { mode: 'update' }>['payload'] = {
      request_id: crypto.randomUUID(), base_revision: this.state.revision!,
    }
    if (draft.title !== this.base!.title) payload.title = draft.title
    if (draft.body && !equal(draft.body, this.base!.body)) payload.body = draft.body
    if (draft.short_summary !== this.base!.short_summary) payload.short_summary = draft.short_summary
    if (draft.overview_markdown !== this.base!.overview_markdown) payload.overview_markdown = draft.overview_markdown
    const changes = tagChanges(draft.tags, this.base!.tags)
    if (Object.keys(changes).length) payload.tag_changes = changes
    return { submitted: draft, command: { mode: 'update', key: draft.entry.key, payload } }
  }

  save = () => this.track(this.submit())

  private async submit(): Promise<SaveReceipt | null> {
    const { draft, dirty, saving, conflict } = this.state
    if (!draft || saving || conflict || (!dirty && !this.pendingSave) || this.abort.signal.aborted) return null
    if (this.state.phase !== 'ready') {
      await this.open()
      return null
    }
    this.publish({ saving: true, problem: '' })
    try {
      const retry = this.pendingSave !== null
      this.pendingSave ??= this.prepare(draft)
      const pending = this.pendingSave
      this.publish({ pending: true })
      const recorded = await this.persist(true)
      this.abort.signal.throwIfAborted()
      if (!recorded && pending.command.mode === 'create') {
        this.publish({ problem: '作成要求をこの端末に保存できません。再試行してください。' })
        return null
      }
      const receipt = await this.services.api.write(pending.command, this.abort.signal)
      this.abort.signal.throwIfAborted()
      if (retry) {
        // 再送で返る版は過去のものになりうる。作成済みの子のキーもここで初めて分かる。
        try {
          const latest = await this.services.api.load(receipt.entry.key, this.abort.signal)
          this.abort.signal.throwIfAborted()
          this.latest = latest
        } catch {
          // 取得に失敗しても、すでに受け取った保存結果は確定する。
          this.abort.signal.throwIfAborted()
        }
      }
      this.accept(receipt, pending)
      await this.persist(true)
      this.abort.signal.throwIfAborted()
      if (pending.command.mode === 'create') await this.listCandidates()
      this.abort.signal.throwIfAborted()
      return receipt
    } catch (error) {
      if (!this.abort.signal.aborted) await this.failedSave(error)
      return null
    } finally {
      this.publish({ saving: false })
    }
  }

  private accept(receipt: SaveReceipt, { submitted }: PendingSave) {
    const current = this.state.draft!
    const known = this.latest?.entry.key === receipt.entry.key ? this.latest : null
    const saved: EditSnapshot = known?.revision === receipt.revision ? { ...known, tags: known.tags ?? submitted.tags } : {
      ...receipt, body: submitted.body, short_summary: submitted.short_summary, overview_markdown: submitted.overview_markdown,
      tags: submitted.tags,
    }
    this.base = fromSnapshot(saved)
    const draft = {
      ...this.base,
      title: current.title === submitted.title ? this.base.title : current.title,
      body: equal(current.body, submitted.body) ? this.base.body : current.body && afterSave(current.body, this.base.body),
      short_summary: current.short_summary === submitted.short_summary ? this.base.short_summary : current.short_summary,
      overview_markdown: current.overview_markdown === submitted.overview_markdown ? this.base.overview_markdown : current.overview_markdown,
      tags: mergeTags(current.tags, submitted.tags, this.base.tags),
    }
    const dirty = changed(draft, this.base)
    this.pendingSave = null
    const newer = known && BigInt(known.revision) > BigInt(receipt.revision) ? known : null
    this.latest = newer ?? saved
    if (newer && !dirty) {
      this.replaceWith(newer)
    } else {
      this.publish({ draft, dirty, pending: false, revision: receipt.revision, conflict: newer, problem: newer ? conflictMessage : '' })
    }
  }

  private async failedSave(error: unknown) {
    const draft = this.state.draft!
    const status = error instanceof ReaderHttpError ? error.status : 0
    if (!(error instanceof EditorInputError) && !(status >= 400 && status < 500 && status !== 408 && status !== 429)) {
      this.publish({ problem: pendingMessage })
      return
    }
    const authored = this.bodyForEditing()
    this.pendingSave = null
    if (authored && authored !== draft.body && this.base) {
      const body = afterSave(authored, this.base.body)
      const restored = { ...draft, body }
      this.publish({ pending: false, draft: restored, dirty: changed(restored, this.base) })
    } else this.publish({ pending: false })
    if (status === 409 && draft.mode === 'update') {
      try {
        await this.refreshConflict(draft.entry.key)
      } catch (cause) {
        this.publish({ phase: 'error', problem: loadError(cause) })
      }
    } else {
      let problem = '保存を受け付けられませんでした。入力を確認してください。'
      if (error instanceof EditorInputError) problem = '入力を確認してください。' + error.message
      if (status === 409) problem = 'Pageを作成できませんでした。IDの重複や作成先を確認してください。'
      if (status === 413) problem = '本文が保存できるサイズを超えています。'
      if ([401, 403, 404].includes(status)) problem = loadError(error)
      this.publish({ problem })
    }
    await this.persist()
  }

  private async refreshConflict(key: string) {
    const latest = await this.services.api.load(key, this.abort.signal)
    this.abort.signal.throwIfAborted()
    this.latest = latest
    this.publish({ phase: 'ready', conflict: latest, problem: conflictMessage })
  }

  private replaceWith(snapshot: EditSnapshot) {
    this.latest = snapshot
    this.base = fromSnapshot(snapshot)
    this.pendingSave = null
    this.publish({
      draft: this.base, phase: 'ready', revision: snapshot.revision, dirty: false, pending: false,
      conflict: null, problem: '', generation: this.state.generation + 1,
    })
  }

  chooseExport(id: string, choice: 'draft' | 'latest') {
    if (!this.state.conflict || this.state.saving) return
    this.publish({ exportConflicts: this.state.exportConflicts.map(item => item.id === id ? { ...item, choice } : item) })
  }

  rebaseConflict = () => {
    const { draft, conflict, saving } = this.state
    if (!conflict || !draft || !this.base || saving) return
    if (conflict.body && draft.body && !equal(draft.body['doc-root'], this.base.body?.['doc-root'])) {
      const older = draft.body.schema_version < conflict.body.schema_version
      // Older clients persisted a provisional v12 without undoVersion.
      // Protect formulas introduced since the base without guessing the
      // original version or changing an outstanding write.
      const losesNewFormulas = this.base.body?.schema_version !== 12 && draft.body.schema_version === 12 &&
        conflict.body.schema_version === 12 && !containsFormulas(draft.body, 2) && containsFormulas(conflict.body, 2)
      if (older || losesNewFormulas) {
        const reason = older ? '以前の形式の下書きで' : '最新版に追加された表関数が失われるため、'
        this.publish({ problem: `${reason} v${conflict.body.schema_version} の本文を上書きできません。必要な箇所をコピーしてから最新版を使用してください。` })
        return
      }
    }
    const latest = fromSnapshot(conflict)
    const merged = mergeExports(draft.body, this.base.body, latest.body, this.state.exportConflicts)
    if (merged.conflicts.some(item => !item.choice)) return
    if (merged.exports && merged.exports.length > 256) {
      this.publish({ problem: '適用後の輸出が上限の256件を超えます。「参照」→「輸出一覧」で不要な輸出を解除してから適用してください。' })
      return
    }
    const rebased = {
      ...latest,
      title: draft.title === this.base.title ? latest.title : draft.title,
      body: rebaseBody(draft.body, this.base.body, latest.body, merged.exports),
      short_summary: draft.short_summary === this.base.short_summary ? latest.short_summary : draft.short_summary,
      overview_markdown: draft.overview_markdown === this.base.overview_markdown ? latest.overview_markdown : draft.overview_markdown,
      tags: mergeTags(draft.tags, this.base.tags, latest.tags),
    }
    this.base = latest
    this.publish({
      draft: rebased, revision: conflict.revision, dirty: changed(rebased, latest),
      conflict: null, problem: '', generation: this.state.generation + 1,
    })
    void this.persist()
  }

  useLatest = () => {
    if (!this.state.conflict || this.state.saving) return
    this.replaceWith(this.state.conflict)
    void this.persist()
  }

  discard = async () => {
    if (!this.base || this.state.saving || this.pendingSave) return
    if (this.state.conflict) this.replaceWith(this.state.conflict)
    else this.publish({ draft: this.base, dirty: false, problem: '', generation: this.state.generation + 1 })
    await this.persist(true)
  }
}

export const editorApi = createEditorApi(
  async (kind, bytes) => (await import('../wasm.ts')).decode(kind, bytes),
  async (kind, value) => (await import('../wasm.ts')).encodeWrite(kind, value),
)
interface CachedSession {
  editor: EditorSession
  closing?: symbol
}
const sessions = new Map<string, Map<string, CachedSession>>()

export function getEditorSession(owner: string, target: EditorTarget): EditorSession {
  let owned = sessions.get(owner)
  if (!owned) {
    owned = new Map()
    sessions.set(owner, owned)
  }
  let cached = owned.get(target.sessionId)
  if (!cached) {
    cached = { editor: new EditorSession(owner, target, {
      api: editorApi, openStore: openDraftStore,
      validateDraft: async body => (await import('../wasm.ts')).validateDraftBody(body),
    }) }
    owned.set(target.sessionId, cached)
  }
  cached.closing = undefined
  return cached.editor
}

export async function listCreateDrafts(store: DraftStore, parent: Entry) {
  const rows = await draftCandidates(store, { mode: 'create', entry: parent })
  return rows.map(({ candidateId, updatedAt }) => ({ candidateId, updatedAt }))
}

export async function reopenCreateDraft(store: DraftStore, parent: Entry, id: string,
  signal: AbortSignal, api: Pick<EditorApi, 'parent'> = editorApi): Promise<EditorTarget> {
  const entry = await api.parent(parent.key, signal)
  const rows = await draftCandidates(store, { mode: 'create', entry })
  const row = rows.find(candidate => candidate.candidateId === id)
  signal.throwIfAborted()
  if (!row) throw new EditorInputError('選んだ下書きが見つかりません。')
  const sessionId = row.local ? row.sessionId : crypto.randomUUID()
  // Reuse a closed local session so its pending request and subsequent changes stay together.
  if (!row.local) await store.write(sessionId, targetKey({ mode: 'create', entry }), row.value)
  signal.throwIfAborted()
  return { mode: 'create', entry, sessionId }
}

export async function releaseEditorSession(owner: string, sessionId: string) {
  const owned = sessions.get(owner)
  const cached = owned?.get(sessionId)
  if (!owned || !cached) return
  const closing = cached.closing = Symbol()
  await cached.editor.whenQuiet()
  if (cached.closing !== closing || sessions.get(owner) !== owned || owned.get(sessionId) !== cached) return
  owned.delete(sessionId)
  if (!owned.size) sessions.delete(owner)
  cached.editor.dispose()
}

onEditorTabClosed((owner, sessionId) => { void releaseEditorSession(owner, sessionId) })

if (typeof window !== 'undefined') {
  window.addEventListener('sousarc-drafts-cleared', event => {
    const owner = (event as CustomEvent<string>).detail
    const owned = sessions.get(owner)
    sessions.delete(owner)
    for (const cached of owned?.values() ?? []) cached.editor.dispose()
  })
}
