import type { Entry } from './types.ts'

export interface RowSelection {
  explicit: ReadonlySet<string>
  anchor: string | null
}

export const emptySelection: RowSelection = { explicit: new Set(), anchor: null }

export function selectRow(selection: RowSelection, visible: readonly string[], key: string,
  { shiftKey, ctrlKey, metaKey }: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }): RowSelection {
  if (shiftKey) {
    const start = selection.anchor === null ? -1 : visible.indexOf(selection.anchor)
    const end = visible.indexOf(key)
    if (start !== -1 && end !== -1) {
      return { explicit: new Set(visible.slice(Math.min(start, end), Math.max(start, end) + 1)), anchor: selection.anchor }
    }
  } else if (ctrlKey || metaKey) {
    const explicit = new Set(selection.explicit)
    if (!explicit.delete(key)) explicit.add(key)
    return { explicit, anchor: key }
  }
  return { explicit: new Set([key]), anchor: key }
}

export function retainSelection(selection: RowSelection, keys: ReadonlySet<string>): RowSelection {
  const anchor = selection.anchor !== null && keys.has(selection.anchor) ? selection.anchor : null
  const explicit = new Set([...selection.explicit].filter(key => keys.has(key)))
  return explicit.size === selection.explicit.size && anchor === selection.anchor ? selection : { explicit, anchor }
}

export function singleSelectedRow({ explicit }: RowSelection, visible: readonly string[]): string | null {
  if (explicit.size !== 1) return null
  return visible.find(key => explicit.has(key)) ?? null
}

export function treeOrder(groups: ReadonlyMap<string | null, readonly Entry[]>, collapsed?: ReadonlySet<string>) {
  const result: Entry[] = []
  function append(parent: string | null) {
    for (const entry of groups.get(parent) ?? []) {
      result.push(entry)
      if (!collapsed?.has(entry.key)) append(entry.key)
    }
  }
  append(null)
  return result
}

export function selectedBranches(order: readonly Entry[], { explicit }: RowSelection) {
  const effective = new Set<string>()
  const roots: string[] = []
  let reached = 0
  for (const { key, parent } of order) {
    const inherited = parent !== null && effective.has(parent)
    const selected = explicit.has(key)
    if (selected) reached++
    if (selected || inherited) effective.add(key)
    if (selected && !inherited) roots.push(key)
  }
  return { effective, roots: reached === explicit.size ? roots : [] }
}
