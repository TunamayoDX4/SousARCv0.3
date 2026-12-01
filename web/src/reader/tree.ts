import type { Entry } from './types.ts'

export function groupEntries(entries: Entry[]) {
  const keys = new Set(entries.map(entry => entry.key))
  const childrenByParent = new Map<string | null, Entry[]>()
  for (const entry of entries) {
    const parent = entry.parent !== null && keys.has(entry.parent) ? entry.parent : null
    const siblings = childrenByParent.get(parent)
    if (siblings) siblings.push(entry)
    else childrenByParent.set(parent, [entry])
  }
  return childrenByParent
}
