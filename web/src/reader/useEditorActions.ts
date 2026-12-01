import { useCallback } from 'react'
import { beginEditing, type ReaderTab, type Tabs } from './tabs.ts'
import type { DocumentHeader, Entry } from './types.ts'

type ChangeTabs = (transition: (previous: Tabs) => Tabs) => void

export function headerActions(header: DocumentHeader | null, create: (entry: Entry) => void, update: (entry: Entry) => void) {
  return {
    createChild: header?.can_create_child_page === true ? () => create(header.entry) : undefined,
    update: header?.can_update_document === true ? () => update(header.entry) : undefined,
  }
}

export function useCreateChildPage(change: ChangeTabs) {
  return useCallback((tab: ReaderTab, entry: Entry) => {
    const sessionId = crypto.randomUUID()
    change(previous => beginEditing(previous, tab.id, { mode: 'create', sessionId, entry }))
  }, [change])
}

export function useUpdateDocument(change: ChangeTabs) {
  return useCallback((tab: ReaderTab, entry: Entry) => {
    const sessionId = crypto.randomUUID()
    change(previous => beginEditing(previous, tab.id, { mode: 'update', sessionId, entry }))
  }, [change])
}
