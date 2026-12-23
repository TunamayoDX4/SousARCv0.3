import { useLayoutEffect, useMemo, useRef, useSyncExternalStore } from 'react'
import { getEditorSession } from '../editor/session.ts'
import type { ReaderTab } from './tabs.ts'
import { editProblem } from './transfer.ts'

export type Editors = { owner: string; tabs: ReaderTab[] }

export function useEditGuard({ owner, tabs }: Editors, keys: ReadonlySet<string>) {
  const sessions = useMemo(() => tabs.flatMap(({ editor }) => editor
    ? [{ entry: editor.entry, session: getEditorSession(owner, editor) }] : []), [owner, tabs])
  function subscribe(notify: () => void) {
    const subscriptions = sessions.map(({ session }) => session.subscribe(notify))
    return () => subscriptions.forEach(unsubscribe => unsubscribe())
  }
  function check() {
    for (const { entry, session } of sessions) {
      if (!keys.has(entry.key)) continue
      const problem = editProblem(session.getSnapshot())
      if (problem) return '「' + entry.title + '」　' + problem
    }
    return ''
  }
  return { problem: useSyncExternalStore(subscribe, check), check }
}

export function useOperation() {
  const current = useRef<AbortController | null>(null)
  useLayoutEffect(() => () => current.current?.abort(), [])
  function start() {
    current.current?.abort()
    current.current = new AbortController()
    return current.current.signal
  }
  return { controller: current, start }
}

export function saveDownload(file: Blob, filename: string) {
  const link = document.createElement('a')
  const url = URL.createObjectURL(file)
  link.href = url
  link.download = filename
  link.click()
  window.setTimeout(() => URL.revokeObjectURL(url), 30000)
}
