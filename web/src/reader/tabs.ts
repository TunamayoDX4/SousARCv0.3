import { storageName } from '../publicPath.ts'
import { paneFor, panes, removeFromLayout, replaceNode, type Layout, type Pane } from './layout.ts'
import { defaultCollectionDisplay, readCollectionDisplay, validCollectionDisplay, type CollectionDisplay } from './collectionSettings.ts'
import type { InspectionLocation } from '../references/inspection.ts'
import type { ReferenceNavigation } from './documentLink.ts'
import type { EditorTarget, Entry, Tree, Workshop } from './types.ts'
import { validDraft, validSearch, type Search, type SearchDraft } from './searchSettings.ts'

export type { Search } from './searchSettings.ts'
type DocumentRef = { key: string; globalTag?: string }
export type CollectionOrigin = 'header' | 'footer'
type CollectionView = { open: boolean; top: number; origin: CollectionOrigin }
export type AnchorRequest = {
  anchor: string
  target?: ReferenceNavigation['target']
  bodySearch?: true
  inspection?: Pick<InspectionLocation, 'key' | 'kind' | 'revision'>
}
export type ReaderTab = {
  id: number
  workshop: string | null
  selection: 'first' | DocumentRef | null
  // 旧形式のスナップショットには、スクロール量の代わりに節アンカーが入っていることがある。
  position: number | string
  anchorRequest?: AnchorRequest
  referenceReturn?: { key: string; anchor: string }
  search: Search | null
  searchDraft?: SearchDraft
  searchTop: number
  showingSearch: boolean
  collectionDisplay?: CollectionDisplay
  collectionView?: CollectionView | null
  tags: boolean
  editor?: EditorTarget
  parentTab?: number
}
export type Tabs = { active: number; tabs: ReaderTab[]; layout: Layout; collectionDefaults?: CollectionDisplay }

export function newTab(id: number, workshop: string | null, display = defaultCollectionDisplay): ReaderTab {
  return { id, workshop, selection: null, position: 0, search: null, searchTop: 0, showingSearch: false, tags: false,
    collectionDisplay: display, collectionView: null }
}

export function initialTabs(display?: CollectionDisplay): Tabs {
  return { ...(display && { collectionDefaults: display }), active: 1, tabs: [{ ...newTab(1, null, display), selection: 'first' }],
    layout: { kind: 'pane', id: 1, tabs: [1], active: 1 } }
}

export function selectTab(state: Tabs, id: number): Tabs {
  if (state.active === id) return state
  const pane = paneFor(state.layout, id)
  if (!pane) return state
  const layout = pane.active === id ? state.layout : replaceNode(state.layout, pane.id, { ...pane, active: id })
  return { ...state, layout, active: id }
}

export function addTab(state: Tabs, workshop: string | null, sourceTab = state.active): Tabs {
  const pane = paneFor(state.layout, sourceTab)
  if (!pane) return state
  const id = state.tabs.reduce((last, tab) => Math.max(last, tab.id), 0) + 1
  const layout = replaceNode(state.layout, pane.id, { ...pane, tabs: [...pane.tabs, id], active: id })
  return { ...state, active: id, tabs: [...state.tabs, newTab(id, workshop, state.collectionDefaults)], layout }
}

export function closeTab(state: Tabs, id: number): Tabs {
  const source = paneFor(state.layout, id)
  if (!source) return state
  const closing = state.tabs.find(tab => tab.id === id)!
  let parent: ReaderTab | undefined
  if (closing.editor?.mode === 'create' && state.active === id) {
    const key = closing.editor.entry.key
    parent = state.tabs.find(tab => tab.id === closing.parentTab && !tab.showingSearch
      && typeof tab.selection === 'object' && tab.selection?.key === key)
    // 元のタブが他の文書に移動したか閉じられた場合は、このタブで親を開く。
    if (!parent) return updateTab(state, id, { editor: undefined, parentTab: undefined })
  }
  const tabs = state.tabs.filter(tab => tab.id !== id)
  if (!tabs.length) {
    const empty = newTab(id + 1, state.tabs[0].workshop, state.collectionDefaults)
    return { ...state, active: empty.id, tabs: [empty], layout: { ...source, active: empty.id, tabs: [empty.id] } }
  }
  const layout = removeFromLayout(state.layout, id)!
  let active = state.active
  if (active === id) {
    const remaining = panes(layout)
    const sourceIndex = panes(state.layout).findIndex(pane => pane.id === source.id)
    active = (remaining.find(pane => pane.id === source.id) ?? remaining[Math.min(sourceIndex, remaining.length - 1)]).active
  }
  const next = { ...state, active, tabs, layout }
  return parent ? selectTab(next, parent.id) : next
}

export function updateTab(state: Tabs, id: number, patch: Partial<ReaderTab>): Tabs {
  return { ...state, tabs: state.tabs.map(tab => {
    if (tab.id !== id) return tab
    const next = { ...tab, ...patch }
    if (next.referenceReturn === tab.referenceReturn && (next.selection !== tab.selection || next.editor || next.showingSearch)) {
      delete next.referenceReturn
    }
    if (!next.anchorRequest || (next.anchorRequest === tab.anchorRequest && (
      next.showingSearch || next.collectionView?.open || next.editor?.sessionId !== tab.editor?.sessionId
      || (!next.editor && next.selection !== tab.selection)
    ))) delete next.anchorRequest
    return next
  }) }
}

export function consumeAnchorRequest(state: Tabs, id: number, request: AnchorRequest, position?: number): Tabs {
  if (state.tabs.find(tab => tab.id === id)?.anchorRequest !== request) return state
  return updateTab(state, id, { anchorRequest: undefined, ...(position !== undefined && { position }) })
}

export function reference(entry: Entry): DocumentRef {
  // WorkShopを持たない利用者も、全体検索からGlobal Tagを開ける。
  return entry.scope === 'global' ? { key: entry.key, globalTag: entry.title } : { key: entry.key }
}

function editingDocument(state: Tabs, key: string) {
  return state.tabs.find(tab => tab.editor?.mode === 'update' && tab.editor.entry.key === key)
}

function openEditedDocument(state: Tabs, editor: ReaderTab, anchorRequest?: AnchorRequest) {
  const next = selectTab(state, editor.id)
  return !anchorRequest && !editor.anchorRequest ? next : updateTab(next, editor.id, { anchorRequest })
}

export function beginEditing(state: Tabs, sourceId: number, editor: EditorTarget): Tabs {
  const source = state.tabs.find(tab => tab.id === sourceId)
  if (!source || source.editor || source.showingSearch || !source.selection
    || (source.selection !== 'first' && source.selection.key !== editor.entry.key)) return state
  if (editor.mode === 'update') {
    const existing = editingDocument(state, editor.entry.key)
    if (existing) return selectTab(state, existing.id)
  }
  const workshop = editor.entry.workshop ?? source.workshop
  const next = editor.mode === 'create' ? addTab(state, workshop, sourceId) : selectTab(state, sourceId)
  return updateTab(next, next.active, { editor, selection: reference(editor.entry), workshop, collectionView: null,
    parentTab: editor.mode === 'create' ? sourceId : undefined })
}

export function savedEditor(state: Tabs, id: number, sessionId: string, entry: Entry): Tabs {
  const tab = state.tabs.find(item => item.id === id)
  if (!tab?.editor || tab.editor.sessionId !== sessionId) return state
  return updateTab(state, id, { editor: { mode: 'update', sessionId, entry }, parentTab: undefined,
    selection: reference(entry), workshop: entry.workshop, position: tab.editor.mode === 'create' ? 0 : tab.position })
}

export function openPageEditorTab(state: Tabs, sourceId: number, editor: EditorTarget): Tabs {
  const existing = state.tabs.find(tab => tab.editor?.sessionId === editor.sessionId
    || (editor.mode === 'update' && tab.editor?.mode === 'update' && tab.editor.entry.key === editor.entry.key))
  if (existing) return selectTab(state, existing.id)
  const next = addTab(state, editor.entry.workshop, sourceId)
  if (next === state) return state
  return updateTab(next, next.active, {
    selection: reference(editor.entry), editor, parentTab: editor.mode === 'create' ? sourceId : undefined,
  })
}

export function exitEditor(state: Tabs, id: number, sessionId: string): Tabs {
  const editor = state.tabs.find(tab => tab.id === id)?.editor
  if (editor?.sessionId !== sessionId) return state
  return editor.mode === 'create' ? closeTab(state, id) : updateTab(state, id, { editor: undefined })
}

// 編集中のタブには下書きと進行中の保存を残し、別の文書や検索は閲覧タブで開く。
export function readingTab(state: Tabs, sourceId: number, workshop: string | null): Tabs {
  const source = state.tabs.find(tab => tab.id === sourceId)
  return source?.editor ? addTab(state, workshop, sourceId) : selectTab(state, sourceId)
}

export function openEntryTab(state: Tabs, sourceId: number, entry: Entry, workshop: string | null,
  anchor: string | null, bodySearch = false, navigation?: ReferenceNavigation): Tabs {
  const source = state.tabs.find(tab => tab.id === sourceId)
  if (!source) return state
  const anchorRequest: AnchorRequest | undefined = anchor === null ? undefined : {
    anchor, ...(bodySearch && { bodySearch: true }), ...(navigation?.target && { target: navigation.target }),
  }
  const editor = editingDocument(state, entry.key)
  if (editor) return openEditedDocument(state, editor, anchorRequest)
  const next = readingTab(state, sourceId, workshop)
  const sameDocument = !source.editor && source.selection !== 'first' && source.selection?.key === entry.key
  return updateTab(next, next.active, { selection: reference(entry), workshop: entry.workshop ?? workshop,
    referenceReturn: navigation?.returnTo && !source.editor && source.selection && source.selection !== 'first'
      ? { key: source.selection.key, anchor: navigation.returnTo } : undefined,
    position: anchor !== null && sameDocument ? source.position : 0,
    anchorRequest,
    showingSearch: false, collectionView: null, tags: entry.kind === 'tag' && source.tags })
}

// Inspection keeps the launching Book or document tab available for a later recheck.
export function openInspectionTab(state: Tabs, sourceId: number, entry: Entry,
  location: InspectionLocation, editor?: EditorTarget): Tabs {
  if (!state.tabs.some(tab => tab.id === sourceId) || entry.key !== location.document) return state
  const { anchor, key, revision, kind } = location
  const anchorRequest: AnchorRequest = { anchor, inspection: { key, revision, kind } }
  if (editor) {
    const existing = editingDocument(state, entry.key)
    if (existing) return updateTab(selectTab(state, existing.id), existing.id, { anchorRequest })
  }
  const next = addTab(state, entry.workshop, sourceId)
  return updateTab(next, next.active, { selection: reference(entry), anchorRequest, editor })
}

export function openAddressTab(state: Tabs, entry: Entry, anchor: string | null = null): Tabs {
  const editor = editingDocument(state, entry.key)
  const anchorRequest = anchor === null ? undefined : { anchor }
  if (editor) return openEditedDocument(state, editor, anchorRequest)
  const opened = state.tabs.find(tab => !tab.editor && tab.id === state.active && typeof tab.selection === 'object'
    && tab.selection?.key === entry.key)
    ?? state.tabs.find(tab => !tab.editor && typeof tab.selection === 'object' && tab.selection?.key === entry.key)
  if (opened) {
    return updateTab(selectTab(state, opened.id), opened.id, {
      selection: reference(entry), workshop: entry.workshop ?? opened.workshop, anchorRequest, showingSearch: false, collectionView: null,
    })
  }

  const empty = state.tabs.filter(tab => tab.selection === null && !tab.showingSearch)
  const available = empty.find(tab => tab.id === state.active) ?? empty[0]
  const next = available ? selectTab(state, available.id) : addTab(state, entry.workshop)
  const tab = next.tabs.find(tab => tab.id === next.active)!
  return updateTab(next, tab.id, {
    selection: reference(entry),
    workshop: entry.workshop ?? tab.workshop,
    position: 0,
    anchorRequest,
    search: null,
    searchTop: 0,
    showingSearch: false,
    collectionView: null,
    tags: entry.kind === 'tag',
  })
}

export function selectedEntry(tab: ReaderTab, tree?: Tree): Entry | null {
  const ref = tab.selection
  if (!ref) return null
  if (ref === 'first') return tree?.entries.find(entry => entry.kind !== 'tag') ?? null
  if (tree) return tree.entries.find(entry => entry.key === ref.key) ?? null
  if (ref.globalTag === undefined) return null
  return { key: ref.key, kind: 'tag', title: ref.globalTag, id: null, parent: null, workshop: null, scope: 'global' }
}

export function reconcileTab(tab: ReaderTab, workshops: Workshop[], tree?: Tree): ReaderTab {
  const workshop = workshops.find(item => item.key === tab.workshop) ?? workshops[0]
  let next = tab
  // Editor sessions load and validate their own document, even when the tree cannot display it.
  if (!tab.editor && tab.workshop !== (workshop?.key ?? null)) next = { ...next, workshop: workshop?.key ?? null }
  if (tab.search?.workshop && !workshops.some(item => item.key === tab.search?.workshop)) {
    next = { ...next, search: null, searchTop: 0, showingSearch: false }
  }
  if (tab.selection === 'first') {
    const entry = selectedEntry(tab, tree)
    return entry ? { ...next, selection: reference(entry) } : next
  }
  if (!tab.editor && tab.selection && (tree || !workshop) && !selectedEntry(tab, tree)) {
    return { ...next, selection: null, position: 0, anchorRequest: undefined,
      collectionView: null, editor: undefined, parentTab: undefined }
  }
  return next
}

const legacyKey = storageName('sousarc.reader.tabs.v1')
const storageKey = storageName('sousarc.reader.tabs.v2')
let writingOwner: string | null = null

function record(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
}

function identifier(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value) && value > 0 && value < Number.MAX_SAFE_INTEGER
}

function offset(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value) && value >= 0
}

function nullableString(value: unknown): value is string | null {
  return value === null || typeof value === 'string'
}

function validEditor(value: unknown, tab: Record<string, unknown>) {
  if (!record(value) || typeof value.sessionId !== 'string' || !value.sessionId || !record(value.entry)) return false
  const entry = value.entry
  if (!record(tab.selection) || tab.selection.key !== entry.key || typeof entry.key !== 'string'
    || typeof entry.title !== 'string' || typeof entry.workshop !== 'string' || tab.workshop !== entry.workshop
    || !nullableString(entry.id) || !nullableString(entry.parent) || tab.showingSearch) return false
  const document = (entry.kind === 'book' || entry.kind === 'page') && entry.scope === null
  if (value.mode === 'create') return document && identifier(tab.parentTab) && tab.parentTab !== tab.id
  return value.mode === 'update' && (document || (entry.kind === 'tag' && (entry.scope === 'book' || entry.scope === 'workshop')))
}

function validCollectionView(value: unknown, tab: Record<string, unknown>) {
  return record(tab.selection) && tab.editor === undefined && record(value) && typeof value.open === 'boolean'
    && offset(value.top) && (value.origin === 'header' || value.origin === 'footer')
}

function validTab(value: unknown): value is ReaderTab {
  if (!record(value) || !identifier(value.id) || !nullableString(value.workshop)) return false
  const { selection, search } = value
  return (selection === null || selection === 'first' || (record(selection) && typeof selection.key === 'string'
      && (selection.globalTag === undefined || typeof selection.globalTag === 'string')))
    && (search === null || validSearch(search))
    && (value.searchDraft === undefined || validDraft(value.searchDraft))
    && (value.collectionDisplay === undefined || validCollectionDisplay(value.collectionDisplay))
    && (value.collectionView == null || validCollectionView(value.collectionView, value))
    && typeof value.showingSearch === 'boolean' && (!value.showingSearch || search !== null)
    && typeof value.tags === 'boolean' && (offset(value.position) || typeof value.position === 'string')
    && offset(value.searchTop) && (value.editor === undefined || validEditor(value.editor, value))
}

// 各タブの所属は1か所だけで、前面のタブは所属するペインでも選択されている。
function validLayout(value: unknown, ids: Set<number>, foreground: number): value is Layout {
  const seen = new Set<number>()
  let activeFound = false
  function visit(node: unknown): boolean {
    if (!record(node) || !identifier(node.id) || seen.has(node.id)) return false
    seen.add(node.id)
    if (node.kind === 'split') return (node.axis === 'columns' || node.axis === 'rows')
      && typeof node.ratio === 'number' && node.ratio > 0 && node.ratio < 1 && visit(node.first) && visit(node.second)
    if (node.kind !== 'pane' || !Array.isArray(node.tabs) || !node.tabs.includes(node.active)) return false
    if (node.active === foreground) activeFound = true
    return node.tabs.every(id => ids.delete(id))
  }
  return visit(value) && activeFound && ids.size === 0
}

export function restoreTabs(owner: string): Tabs {
  writingOwner = owner
  const display = readCollectionDisplay(owner)
  try {
    // window.open では元のタブの sessionStorage が初回に複製される。
    if (typeof window !== 'undefined' && window.opener &&
      (performance.getEntriesByType('navigation')[0] as PerformanceNavigationTiming | undefined)?.type === 'navigate') {
      return initialTabs(display)
    }
    const current = sessionStorage.getItem(storageKey)
    const saved: unknown = JSON.parse(current ?? sessionStorage.getItem(legacyKey) ?? 'null')
    if (record(saved) && saved.owner === owner && identifier(saved.active)
      && Array.isArray(saved.tabs) && saved.tabs.every(validTab)
      && new Set(saved.tabs.map(tab => tab.id)).size === saved.tabs.length
      && saved.tabs.some(tab => tab.id === saved.active)) {
      const ids = saved.tabs.map(tab => tab.id)
      const sessions = saved.tabs.flatMap(tab => tab.editor ? [tab.editor.sessionId] : [])
      if (new Set(sessions).size !== sessions.length) return initialTabs(display)
      const layout = current === null ? { kind: 'pane', id: 1, tabs: ids, active: saved.active } satisfies Pane : saved.layout
      if (validLayout(layout, new Set(ids), saved.active)) {
        const tabs = saved.tabs.map(({ anchorRequest: _request, referenceReturn: _return, ...tab }) => ({
          ...tab, collectionDisplay: tab.collectionDisplay ?? display ?? defaultCollectionDisplay,
        }))
        return { ...(display && { collectionDefaults: display }), active: saved.active, tabs, layout }
      }
    }
  } catch { /* 保存領域を使用できない場合や壊れた記録は、初回表示として扱う。 */ }
  return initialTabs(display)
}

export function saveTabs(owner: string, state: Tabs) {
  // ログアウト後に届く pagehide で、破棄した記録を書き戻さない。
  if (owner !== writingOwner) return false
  try {
    const tabs = state.tabs.map(({ anchorRequest: _request, referenceReturn: _return, ...tab }) => tab)
    sessionStorage.setItem(storageKey, JSON.stringify({ owner, ...state, tabs }))
    sessionStorage.removeItem(legacyKey)
    return true
  } catch { return false }
}

export function forgetTabs() {
  writingOwner = null
  try {
    sessionStorage.removeItem(storageKey)
    sessionStorage.removeItem(legacyKey)
  } catch { /* 保存領域が無効な場合。 */ }
}
