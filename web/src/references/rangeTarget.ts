import type { BlockNode, EditableBody, InlineNode } from '../reader/types.ts'
import type { Endpoint, RangeTarget } from './types.ts'

type Inline = InlineNode<true>
type Parent = { anchor: string; children: Inline[] }
type Offsets = { from: number; to: number }
type Layout = Parent & { text: string; leaves: Map<string, Offsets> }

const graphemes = new Intl.Segmenter('ja', { granularity: 'grapheme' })

// Search the authored tree only. A function result is never an editable parent.
function findParent(body: EditableBody, key: string): Parent | undefined {
  let found: Parent | undefined
  let duplicate = false
  function match(anchor: string, children: Inline[]) {
    if (found) duplicate = true
    found = { anchor, children }
  }
  function visit(block: BlockNode<true>, anchor: string) {
    switch (block.type) {
      case 'paragraph':
        if (block.key === key) match(anchor, block.children)
        break
      case 'table':
        for (const row of block.body.rows) for (const cell of row.cols) {
          if (cell.type === 'table_cell' && cell.key === key) match(anchor, cell.children)
        }
        break
      case 'list':
        for (const item of block.children) for (const child of item.children) visit(child, anchor)
        break
      case 'section': case 'quote': case 'box': case 'collapse':
        for (const child of block.children) visit(child, block.type === 'section' ? block.anchor : anchor)
    }
  }
  visit(body['doc-root'], body['doc-root'].anchor)
  return duplicate ? undefined : found
}

function layout(body: EditableBody, parent: string): Layout | undefined {
  const source = findParent(body, parent)
  if (!parent || !source?.anchor) return
  const leaves = new Map<string, Offsets>()
  let text = ''
  function append(nodes: Inline[]): boolean {
    for (const node of nodes) {
      if ('children' in node && node.type !== 'ruby') {
        if (!append(node.children)) return false
      } else {
        if (!node.key || leaves.has(node.key) || node.key === parent) return false
        const from = text.length
        // A control forces a grapheme break on both sides, even before a combining mark.
        text += 'text' in node ? node.text : '\0'
        leaves.set(node.key, { from, to: text.length })
      }
    }
    return true
  }
  return append(source.children) ? { ...source, text, leaves } : undefined
}

// Count within the keyed leaf, then check the actual boundary across adjacent marks.
function boundary(text: string, at: number) {
  return Number.isSafeInteger(at) && at >= 0 && at <= text.length &&
    (at === 0 || at === text.length || graphemes.segment(text).containing(at)?.index === at)
}

// Bind each side to the selected leaf so outside insertions stay outside.
function owns({ from, to }: Offsets, at: number, start: boolean) {
  return start ? from <= at && at < to : from < at && at <= to
}

function* points(source: Layout, leaf: Offsets) {
  const { from, to } = leaf
  let offset = 0
  for (const part of graphemes.segment(source.text.slice(from, to))) {
    yield { at: from + part.index, offset }
    offset++
  }
  yield { at: to, offset }
}

function endpoint(source: Layout, at: number, start: boolean): Endpoint | undefined {
  if (!boundary(source.text, at)) return
  for (const [key, leaf] of source.leaves) {
    if (!owns(leaf, at, start)) continue
    for (const point of points(source, leaf)) {
      if (point.at === at) return { key, offset: point.offset }
      if (point.at > at) return
    }
  }
  return undefined
}

function position(source: Layout, point: Endpoint, start: boolean): number | undefined {
  const leaf = source.leaves.get(point.key)
  if (!leaf || !Number.isSafeInteger(point.offset) || point.offset < 0 || point.offset > leaf.to - leaf.from) return
  for (const { at, offset } of points(source, leaf)) {
    if (offset === point.offset) return owns(leaf, at, start) && boundary(source.text, at) ? at : undefined
  }
  return undefined
}

function targetAt(source: Layout, parent: string, from: number, to: number): RangeTarget | undefined {
  if (from >= to) return
  const start = endpoint(source, from, true), end = endpoint(source, to, false)
  return start && end ? { kind: 'range', parent, start, end } : undefined
}

/** Parent-relative UTF-16 offsets. LF, whole ruby, image, function and reference each occupy one unit. */
export function rangeFromOffsets(body: EditableBody, parent: string, from: number, to: number): RangeTarget | undefined {
  const source = layout(body, parent)
  return source && targetAt(source, parent, from, to)
}

/** The physical line containing a caret, excluding its explicit line break. */
export function lineTarget(body: EditableBody, parent: string, at: number): RangeTarget | undefined {
  const source = layout(body, parent)
  if (!source || !boundary(source.text, at)) return
  const { text } = source
  // A caret inside CRLF already failed the grapheme check above.
  const breaks = '\r\n\u2028\u2029'
  let from = at, to = at
  while (from > 0 && !breaks.includes(text[from - 1])) from--
  while (to < text.length && !breaks.includes(text[to])) to++
  return targetAt(source, parent, from, to)
}

function resolve(source: Layout, target: RangeTarget): Offsets | undefined {
  const from = position(source, target.start, true), to = position(source, target.end, false)
  return from !== undefined && to !== undefined && from < to ? { from, to } : undefined
}

export function rangeOffsets(body: EditableBody, target: RangeTarget): Offsets | undefined {
  const source = layout(body, target.parent)
  return source && resolve(source, target)
}

/** Select authored inlines. Retrieval still requires the Rust basis check against this snapshot. */
export function selectRange(body: EditableBody, target: RangeTarget): { inlines: Inline[]; anchor: string } | undefined {
  const source = layout(body, target.parent)
  if (!source) return
  const offsets = resolve(source, target)
  if (!offsets) return
  const { from, to } = offsets
  const { leaves, children, anchor } = source
  function clip<T extends Inline>(nodes: T[]): T[] {
    const result: T[] = []
    for (const node of nodes) {
      if ('children' in node && node.type !== 'ruby') {
        const children = clip(node.children)
        if (children.length) result.push({ ...node, children })
      } else {
        const leaf = leaves.get(node.key)!
        if (leaf.from >= to || leaf.to <= from || leaf.from === leaf.to) continue
        result.push('text' in node
          ? { ...node, text: node.text.slice(Math.max(0, from - leaf.from), to - leaf.from) }
          : node)
      }
    }
    return result
  }
  return { inlines: clip(children), anchor }
}
