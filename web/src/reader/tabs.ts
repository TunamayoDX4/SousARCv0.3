import type { Entry, Tree, Workshop } from './types.ts'

export type Search = { query: string; workshop: string | null }
type DocumentRef = { key: string; globalTag?: string }
export type ReaderTab = {
  id: number
  workshop: string | null
  selection: 'first' | DocumentRef | null
  // 検索から開いた直後は節のアンカー、表示後はスクロール量を記録する。
  position: number | string
  search: Search | null
  searchTop: number
  showingSearch: boolean
  tags: boolean
}
export type Tabs = { active: number; tabs: ReaderTab[] }

export function newTab(id: number, workshop: string | null): ReaderTab {
  return { id, workshop, selection: null, position: 0, search: null, searchTop: 0, showingSearch: false, tags: false }
}

export function initialTabs(): Tabs {
  return { active: 1, tabs: [{ ...newTab(1, null), selection: 'first' }] }
}

export function addTab(state: Tabs, workshop: string | null): Tabs {
  const id = state.tabs.reduce((last, tab) => Math.max(last, tab.id), 0) + 1
  return { active: id, tabs: [...state.tabs, newTab(id, workshop)] }
}

export function closeTab(state: Tabs, id: number): Tabs {
  const index = state.tabs.findIndex(tab => tab.id === id)
  if (index < 0) return state
  const tabs = state.tabs.filter(tab => tab.id !== id)
  if (!tabs.length) {
    const empty = newTab(id + 1, state.tabs[index].workshop)
    return { active: empty.id, tabs: [empty] }
  }
  const active = state.active === id ? tabs[Math.min(index, tabs.length - 1)].id : state.active
  return { active, tabs }
}

export function updateTab(state: Tabs, id: number, patch: Partial<ReaderTab>): Tabs {
  return { ...state, tabs: state.tabs.map(tab => tab.id === id ? { ...tab, ...patch } : tab) }
}

export function reference(entry: Entry): DocumentRef {
  // WorkShopを持たない利用者も、全体検索からGlobal Tagを開ける。
  return entry.scope === 'global' ? { key: entry.key, globalTag: entry.title } : { key: entry.key }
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
  if (tab.workshop !== (workshop?.key ?? null)) next = { ...next, workshop: workshop?.key ?? null }
  if (tab.search?.workshop && !workshops.some(item => item.key === tab.search?.workshop)) {
    next = { ...next, search: null, searchTop: 0, showingSearch: false }
  }
  if (tab.selection === 'first') {
    const entry = selectedEntry(tab, tree)
    return entry ? { ...next, selection: reference(entry) } : next
  }
  if (tab.selection && (tree || !workshop) && !selectedEntry(tab, tree)) {
    return { ...next, selection: null, position: 0 }
  }
  return next
}

const storageKey = 'sousarc.reader.tabs.v1'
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

function validTab(value: unknown): value is ReaderTab {
  if (!record(value) || !identifier(value.id) || !nullableString(value.workshop)) return false
  const { selection, search } = value
  return (selection === null || selection === 'first' || (record(selection) && typeof selection.key === 'string'
      && (selection.globalTag === undefined || typeof selection.globalTag === 'string')))
    && (search === null || (record(search) && typeof search.query === 'string' && nullableString(search.workshop)))
    && typeof value.showingSearch === 'boolean' && (!value.showingSearch || search !== null)
    && typeof value.tags === 'boolean' && (offset(value.position) || typeof value.position === 'string')
    && offset(value.searchTop)
}

export function restoreTabs(owner: string): Tabs {
  writingOwner = owner
  try {
    // window.open では元のタブの sessionStorage が初回に複製される。
    if (typeof window !== 'undefined' && window.opener &&
      (performance.getEntriesByType('navigation')[0] as PerformanceNavigationTiming | undefined)?.type === 'navigate') {
      return initialTabs()
    }
    const saved: unknown = JSON.parse(sessionStorage.getItem(storageKey) ?? 'null')
    if (record(saved) && saved.owner === owner && identifier(saved.active)
      && Array.isArray(saved.tabs) && saved.tabs.every(validTab)
      && new Set(saved.tabs.map(tab => tab.id)).size === saved.tabs.length
      && saved.tabs.some(tab => tab.id === saved.active)) {
      return { active: saved.active, tabs: saved.tabs }
    }
  } catch { /* 保存領域を使用できない場合や壊れた記録は、初回表示として扱う。 */ }
  return initialTabs()
}

export function saveTabs(owner: string, state: Tabs) {
  // ログアウト後に届く pagehide で、破棄した記録を書き戻さない。
  if (owner !== writingOwner) return
  try { sessionStorage.setItem(storageKey, JSON.stringify({ owner, ...state })) } catch { /* メモリー内で閲覧を続ける。 */ }
}

export function forgetTabs() {
  writingOwner = null
  try { sessionStorage.removeItem(storageKey) } catch { /* 保存領域が無効な場合。 */ }
}
