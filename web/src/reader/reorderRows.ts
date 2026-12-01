import type { Entry, Tree } from './types.ts'

export interface ReorderRow {
  entry: Entry
  siblings: Entry[]
  index: number
  revision: string
}

export function reorderRows(tree: Tree) {
  const groupKey = (parent: string | null, kind: Entry['kind']) => JSON.stringify([parent, kind])
  const revisions = new Map(tree.order_versions?.map(group =>
    [groupKey(group.parent, group.kind), group.revision]))
  const groups = new Map<string, Entry[]>()
  for (const entry of tree.entries) {
    if (entry.workshop !== tree.workshop.key) continue
    if (entry.kind === 'tag' && entry.scope !== 'workshop' && entry.scope !== 'book') continue
    // 表示上はルートに補われた行も、保存時の親が異なれば別の兄弟として扱う。
    const key = groupKey(entry.parent, entry.kind)
    const siblings = groups.get(key)
    if (siblings) siblings.push(entry)
    else groups.set(key, [entry])
  }
  const rows = new Map<string, ReorderRow>()
  for (const [key, siblings] of groups) {
    if (siblings.length < 2) continue
    const revision = revisions.get(key) ?? '0'
    siblings.forEach((entry, index) => rows.set(entry.key, { entry, siblings, index, revision }))
  }
  return rows
}
