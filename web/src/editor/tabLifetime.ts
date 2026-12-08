import type { ReaderTab } from '../reader/tabs.ts'

type ClosedTabListener = (owner: string, sessionId: string) => void
const listeners = new Set<ClosedTabListener>()

export function onEditorTabClosed(listener: ClosedTabListener) {
  listeners.add(listener)
  return () => { listeners.delete(listener) }
}

export function releaseClosedEditorTabs(owner: string, previous: ReadonlySet<string>, tabs: readonly ReaderTab[]) {
  const current = new Set(tabs.flatMap(tab => tab.editor ? [tab.editor.sessionId] : []))
  for (const id of previous) {
    if (current.has(id)) continue
    for (const notify of listeners) notify(owner, id)
  }
  return current
}
