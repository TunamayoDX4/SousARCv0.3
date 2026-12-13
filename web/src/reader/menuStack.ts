import type { MenuHit, MenuItem, MenuLayer, MenuOperation, MenuSnapshot } from './contextMenuTypes.ts'

function addItems(items: MenuItem[], additions: MenuItem[]) {
  for (let item of additions) {
    const id = item.kind === 'separator' ? undefined : item.id
    const index = id === undefined ? -1 : items.findIndex(previous => previous.kind !== 'separator' && previous.id === id)
    if (item.kind === 'submenu') {
      const previous = items[index]
      const children = previous?.kind === 'submenu' ? previous.items : []
      addItems(children, item.items)
      item = { ...item, items: children }
    }
    if (index < 0) items.push(item)
    else items[index] = item
  }
}

function removeItems(items: MenuItem[], ids: Set<string>): MenuItem[] {
  return items.flatMap<MenuItem>(item => {
    if (item.kind === 'separator') return [item]
    if (item.id !== undefined && ids.has(item.id)) return []
    return [item.kind === 'submenu' ? { ...item, items: removeItems(item.items, ids) } : item]
  })
}

function normalize(items: MenuItem[]): MenuItem[] {
  const normalized: MenuItem[] = []
  let separated = false
  for (let item of items) {
    if (item.kind === 'separator') {
      separated = normalized.length > 0
      continue
    }
    if (item.kind === 'submenu') {
      const children = normalize(item.items)
      if (!children.length) continue
      item = { ...item, items: children }
    }
    if (separated) normalized.push({ kind: 'separator' })
    normalized.push(item)
    separated = false
  }
  return normalized
}

export function composeMenu(operations: MenuOperation[]): MenuItem[] {
  let items: MenuItem[] = []
  for (const operation of operations) {
    switch (operation.op) {
      case 'reset': items = []; break
      case 'add': addItems(items, operation.items); break
      case 'remove': items = removeItems(items, new Set(operation.ids)); break
    }
  }
  // A later add can complete a trailing separator or extend an existing submenu.
  return normalize(items)
}

type Registration = { layer: MenuLayer; selector?: string }
const menuLayers = new WeakMap<Element, Set<Registration>>()

// A selector delegates to the closest matching descendant. This also covers
// DOM replaced by ProseMirror without a React mount/unmount for each block.
export function registerMenuLayer(element: Element, layer: MenuLayer, selector?: string): () => void {
  let layers = menuLayers.get(element)
  if (!layers) {
    layers = new Set()
    menuLayers.set(element, layers)
  }
  const registration = { layer, selector }
  layers.add(registration)
  return () => { layers.delete(registration) }
}

export function resolveMenu(hit: MenuHit): MenuItem[] {
  const path: Element[] = []
  for (let element: Element | null = hit.element; element; element = element.parentElement) path.push(element)
  path.reverse()
  const layers = path.map(() => [] as MenuLayer[])
  for (const [index, element] of path.entries()) {
    for (const { layer, selector } of menuLayers.get(element) ?? []) {
      const at = selector ? path.findLastIndex((node, i) => i > index && node.matches(selector)) : index
      if (at >= 0) layers[at].push(layer)
    }
  }
  return composeMenu(layers.flatMap(level => level.flatMap(layer => layer(hit))))
}

function snapshotItems(items: MenuItem[]): MenuSnapshot['items'] {
  return items.map(item => {
    if (item.kind === 'separator') return { kind: 'separator' }
    const { kind, id = '', label, disabled = false } = item
    return kind === 'action'
      ? { kind, id, label, disabled, danger: item.danger ?? false }
      : { kind, id, label, disabled, items: snapshotItems(item.items) }
  })
}

export function menuSnapshot(items: MenuItem[]): MenuSnapshot | null {
  const normalized = composeMenu([{ op: 'add', items }])
  return normalized.length ? { items: snapshotItems(normalized) } : null
}
