export type Pane = { kind: 'pane'; id: number; tabs: number[]; active: number }
export type Split = { kind: 'split'; id: number; axis: 'columns' | 'rows'; ratio: number; first: Layout; second: Layout }
export type Layout = Pane | Split
export type Edge = 'left' | 'right' | 'top' | 'bottom'
export type DropTarget =
  | { kind: 'group'; pane: number; before?: number; after?: number }
  | { kind: 'split'; pane: number; edge: Edge }
export type Size = { width: number; height: number }
export type Metrics = { leaf: Size; gap: number }

export function panes(root: Layout): Pane[] {
  return root.kind === 'pane' ? [root] : [...panes(root.first), ...panes(root.second)]
}

export function paneFor(root: Layout, tab: number) {
  return panes(root).find(pane => pane.tabs.includes(tab))
}

export function replaceNode(root: Layout, id: number, replacement: Layout): Layout {
  if (root.id === id) return replacement
  if (root.kind === 'pane') return root
  const first = replaceNode(root.first, id, replacement)
  const second = replaceNode(root.second, id, replacement)
  return first === root.first && second === root.second ? root : { ...root, first, second }
}

// 空の葉を除き、片側だけが残った境界を畳む。
export function removeFromLayout(root: Layout, tab: number): Layout | null {
  if (root.kind === 'pane') {
    const index = root.tabs.indexOf(tab)
    if (index < 0) return root
    const tabs = root.tabs.filter(id => id !== tab)
    if (!tabs.length) return null
    return { ...root, tabs, active: root.active === tab ? tabs[Math.min(index, tabs.length - 1)] : root.active }
  }
  const first = removeFromLayout(root.first, tab)
  const second = removeFromLayout(root.second, tab)
  if (!first || !second) return first ?? second
  return first === root.first && second === root.second ? root : { ...root, first, second }
}

function maxNodeId(root: Layout): number {
  return root.kind === 'pane' ? root.id : Math.max(root.id, maxNodeId(root.first), maxNodeId(root.second))
}

export function moveLayout(root: Layout, tab: number, target: DropTarget): Layout {
  if (!paneFor(root, tab)) return root
  const rest = removeFromLayout(root, tab)
  const dest = rest && panes(rest).find(pane => pane.id === target.pane)
  if (!rest || !dest) return root
  if (target.kind === 'group') {
    const anchor = target.before ?? target.after
    const index = anchor === undefined ? dest.tabs.length : dest.tabs.indexOf(anchor)
    if (index < 0) return root
    const tabs = [...dest.tabs]
    tabs.splice(index + (target.after === undefined ? 0 : 1), 0, tab)
    return replaceNode(rest, dest.id, { ...dest, tabs, active: tab })
  }
  return splitPane(rest, dest, tab, target.edge, maxNodeId(root) + 1)
}

export function splitPane(root: Layout, dest: Pane, tab: number, edge: Edge, id = maxNodeId(root) + 1): Layout {
  const next: Pane = { kind: 'pane', id, tabs: [tab], active: tab }
  const leading = edge === 'left' || edge === 'top'
  return replaceNode(root, dest.id, { kind: 'split', id: id + 1,
    axis: edge === 'left' || edge === 'right' ? 'columns' : 'rows', ratio: 0.5,
    first: leading ? next : dest, second: leading ? dest : next })
}

export function minimumSize(root: Layout, metrics: Metrics): Size {
  if (root.kind === 'pane') return metrics.leaf
  const a = minimumSize(root.first, metrics)
  const b = minimumSize(root.second, metrics)
  return root.axis === 'columns'
    ? { width: a.width + metrics.gap + b.width, height: Math.max(a.height, b.height) }
    : { width: Math.max(a.width, b.width), height: a.height + metrics.gap + b.height }
}

export function splitBounds(split: Split, size: Size, metrics: Metrics) {
  const axis = split.axis === 'columns' ? 'width' : 'height'
  const span = Math.max(0, size[axis] - metrics.gap)
  const min = minimumSize(split.first, metrics)[axis]
  const max = span - minimumSize(split.second, metrics)[axis]
  const first = Math.min(max, Math.max(min, span * split.ratio))
  return { span, min, max, first }
}

function sizeOfPane(root: Layout, id: number, size: Size, metrics: Metrics): Size | null {
  if (root.kind === 'pane') return root.id === id ? size : null
  const { first, span } = splitBounds(root, size, metrics)
  const axis = root.axis === 'columns' ? 'width' : 'height'
  return sizeOfPane(root.first, id, { ...size, [axis]: first }, metrics)
    ?? sizeOfPane(root.second, id, { ...size, [axis]: span - first }, metrics)
}

export function canDrop(root: Layout, tab: number, target: DropTarget, size: Size, metrics: Metrics): boolean {
  if (!paneFor(root, tab)) return false
  if (target.kind === 'group') return moveLayout(root, tab, target) !== root
  const rest = removeFromLayout(root, tab)
  if (!rest) return false
  return canSplitPane(rest, target.pane, target.edge, size, metrics)
}

export function canSplitPane(root: Layout, pane: number, edge: Edge, size: Size, metrics: Metrics): boolean {
  const minimum = minimumSize(root, metrics)
  if (size.width < minimum.width || size.height < minimum.height) return false
  const available = sizeOfPane(root, pane, size, metrics)
  if (!available) return false
  const axis = edge === 'left' || edge === 'right' ? 'width' : 'height'
  return available[axis] >= 2 * metrics.leaf[axis] + metrics.gap
}

export function resizeLayout(root: Layout, id: number, ratio: number): Layout {
  if (root.kind !== 'split' || !Number.isFinite(ratio) || ratio <= 0 || ratio >= 1) return root
  if (root.id === id) return root.ratio === ratio ? root : { ...root, ratio }
  const first = resizeLayout(root.first, id, ratio)
  const second = resizeLayout(root.second, id, ratio)
  return first === root.first && second === root.second ? root : { ...root, first, second }
}
