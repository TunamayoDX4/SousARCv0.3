import type { Entry, Tree } from './types.ts'

export function applySavedEntry(tree: Tree, entry: Entry): Tree {
  if (tree.workshop.key !== entry.workshop) return tree
  const entries = tree.entries.some(item => item.key === entry.key)
    ? tree.entries.map(item => item.key === entry.key ? { ...entry, parent: item.parent } : item)
    : [...tree.entries, entry]
  return { ...tree, entries }
}

export function groupEntries(entries: Entry[]) {
  const keys = new Set(entries.map(entry => entry.key))
  const childrenByParent = new Map<string | null, Entry[]>()
  for (const entry of entries) {
    const parent = entry.parent !== null && keys.has(entry.parent) ? entry.parent : null
    const siblings = childrenByParent.get(parent)
    if (siblings) siblings.push(entry)
    else childrenByParent.set(parent, [entry])
  }
  // 保存直後に追加されたPageも、権威からツリーが戻るまで正しい位置に表示する。
  for (const siblings of childrenByParent.values()) {
    siblings.sort((a, b) => kindOrder(a) - kindOrder(b))
  }
  return childrenByParent
}

function kindOrder(entry: Entry) {
  if (entry.kind !== 'tag') return 0
  return entry.scope === 'global' ? 2 : 1
}

export interface EntryCount {
  directPages: number
  documents: number
  documentsWithTags?: number
}

export function countEntries(childrenByParent: ReadonlyMap<string | null, readonly Entry[]>) {
  const counts = new Map<string, EntryCount>()

  function countBranch(entry: Entry): number {
    let directPages = 0
    let documents = 1
    let bookTags = 0
    for (const child of childrenByParent.get(entry.key) ?? []) {
      if (child.kind === 'page') {
        directPages++
        documents += countBranch(child)
      } else if (child.kind === 'tag' && child.scope === 'book') {
        bookTags++
      }
    }
    const count: EntryCount = { directPages, documents }
    if (entry.kind === 'book') count.documentsWithTags = documents + bookTags
    counts.set(entry.key, count)
    return documents
  }

  for (const root of childrenByParent.get(null) ?? []) {
    if (root.kind !== 'tag') countBranch(root)
  }
  return counts
}
