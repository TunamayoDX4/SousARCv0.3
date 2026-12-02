import { paneFor, splitPane } from './layout.ts'
import { addTab, beginEditing, newTab, readingTab, reference, selectTab, updateTab, type Tabs } from './tabs.ts'
import type { Entry, Tree } from './types.ts'

export type Destination = 'replace' | 'tab' | 'bottom' | 'right'
export type DocumentAction = 'open' | 'duplicate' | 'edit' | 'createPage'

export function navigateFromMenu(state: Tabs, sourceId: number, entry: Entry, workshop: string | null,
  action: DocumentAction, destination: Destination, sessionId: string): Tabs {
  const source = state.tabs.find(tab => tab.id === sourceId)
  const pane = paneFor(state.layout, sourceId)
  if (!source || !pane) return state
  const shop = entry.workshop ?? workshop

  if (action === 'edit') {
    if (entry.scope === 'global') return state
    const existing = state.tabs.find(tab => tab.editor?.mode === 'update' && tab.editor.entry.key === entry.key)
    if (existing) return selectTab(state, existing.id)
  }
  if (action === 'createPage' && entry.kind === 'tag') return state
  let next: Tabs
  if (destination === 'bottom' || destination === 'right') {
    const id = Math.max(...state.tabs.map(tab => tab.id)) + 1
    next = { active: id, tabs: [...state.tabs, newTab(id, shop)], layout: splitPane(state.layout, pane, id, destination) }
  } else if (destination === 'tab' || action === 'createPage') {
    next = addTab(state, shop, sourceId)
  } else {
    next = readingTab(state, sourceId, shop)
  }

  const sameDocument = !source.showingSearch && (source.selection === 'first' ||
    (typeof source.selection === 'object' && source.selection?.key === entry.key))
  const position = sameDocument && (action === 'duplicate' || action === 'edit') ? source.position : 0
  next = updateTab(next, next.active, {
    selection: reference(entry), workshop: shop, tags: source.tags && entry.kind === 'tag', showingSearch: false, position,
  })
  if (action === 'createPage') return updateTab(next, next.active, {
    editor: { mode: 'create', sessionId, entry }, parentTab: sourceId,
  })
  return action === 'edit' ? beginEditing(next, next.active, { mode: 'update', sessionId, entry }) : next
}

// Rebind every open descendant to its authoritative destination, including the parents of unsaved pages.
export function followMovedDocuments(state: Tabs, destination: Tree): Tabs {
  const entries = new Map(destination.entries.filter(entry => entry.workshop === destination.workshop.key)
    .map(entry => [entry.key, entry]))
  const tabs = state.tabs.map(tab => {
    const key = typeof tab.selection === 'object' && tab.selection?.key
    const entry = key && entries.get(key)
    if (!entry || tab.workshop === entry.workshop) return tab
    return { ...tab, workshop: entry.workshop, editor: tab.editor && { ...tab.editor, entry } }
  })
  return { ...state, tabs }
}
