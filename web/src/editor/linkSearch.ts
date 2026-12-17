import { groupEntries } from '../reader/tree.ts'
import { initialDraft, methodNames, scopedSettings, searchInput } from '../reader/searchSettings.ts'
import type { SearchCapabilities, SearchHit, SearchInput } from '../reader/searchTypes.ts'
import type { Entry, Tree } from '../reader/types.ts'

export const linkSearchLimit = 50
export type LinkSearchMethod = 'standard' | keyof typeof methodNames

export function linkSearchInput(query: string, workshop: string | null, book: string | undefined,
  method: LinkSearchMethod, kinds: Entry['kind'][], anchorKey: string | undefined, available: SearchCapabilities): SearchInput {
  const defaults = initialDraft(null, !!workshop).settings
  const methods = method === 'standard' ? defaults.methods : { [method]: 1 }
  const settings = scopedSettings({ ...defaults, methods, kinds }, available)
  const input = searchInput({ query, workshop, book, settings, context: anchorKey ? { anchor_page: anchorKey } : undefined })
  // Ordinary queries split at whitespace. A regular expression is a single pattern.
  if (method === 'regex') {
    input.condition = { term: query.trim() }
    delete input.query
  }
  return { ...input, limit: linkSearchLimit }
}

interface LinkCandidate {
  entry: Entry
  depth: number
  snippet?: string
}

export function browseLinkCandidates(tree: Tree, kinds: Entry['kind'][], book?: Entry): LinkCandidate[] {
  const groups = groupEntries(tree.entries)
  const roots = book ? [book] : groups.get(null) ?? []
  const pending = roots.map(entry => ({ entry, depth: 0 })).reverse()
  const candidates: LinkCandidate[] = []
  while (pending.length) {
    const row = pending.pop()!
    if (kinds.includes(row.entry.kind)) candidates.push(row)
    const children = groups.get(row.entry.key) ?? []
    for (let index = children.length - 1; index >= 0; index--) {
      pending.push({ entry: children[index], depth: row.depth + 1 })
    }
  }
  return candidates
}

export function searchLinkCandidates(hits: SearchHit[]): LinkCandidate[] {
  const candidates: LinkCandidate[] = []
  const keys = new Set<string>()
  for (const { entry, snippet } of hits) {
    if (keys.has(entry.key)) continue
    keys.add(entry.key)
    candidates.push({ entry, snippet, depth: 0 })
    if (candidates.length === linkSearchLimit) break
  }
  return candidates
}
