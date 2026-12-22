import { inlineLabel } from '../functions/values.ts'
import { layoutTableRows, type TableLayout } from '../reader/tableGrid.ts'
import type { InlineNode, RealTableCell, TableNode } from '../reader/types.ts'
import type { GridArea } from '../references/gridTarget.ts'
import type { ReferenceTarget } from '../references/types.ts'
import { rowLabel, type TargetIndex } from './referenceTargets.ts'

export function inlineTarget(target?: ReferenceTarget) {
  return target?.kind === 'cell' || target?.kind === 'range'
}

/** A mismatch in the stored basis can only be repaired by a fresh user choice. */
export function usableRangeBasis(checked: string | undefined, original: string | undefined, explicitlySelected: boolean) {
  return checked && /^[0-9a-f]{64}$/.test(checked) && (explicitlySelected || checked === original) ? checked : undefined
}

export function pickerGrid(table: TableNode<true>) {
  try {
    return layoutTableRows(table.body.rows, table.header.settings.header_position)
  } catch (error) {
    if (error instanceof RangeError) return undefined
    throw error
  }
}

export function rangeParents(index: TargetIndex) {
  const parents = new Map<string, { label: string; children: InlineNode<true>[] }>()
  for (const row of index.rows.values()) {
    if (row.block.type === 'paragraph') parents.set(row.key, { label: rowLabel(row), children: row.block.children })
    if (row.block.type !== 'table') continue
    const grid = pickerGrid(row.block)
    for (const slots of grid?.byRow ?? []) for (const slot of slots) {
      const { cell } = slot
      if (cell.type === 'table_cell') parents.set(cell.key, {
        label: rowLabel(row) + '　' + (slot.row + 1) + '行 ' + (slot.col + 1) + '列　' +
          (inlineLabel(cell.children).slice(0, 48) || '空欄'),
        children: cell.children,
      })
    }
  }
  return parents
}

/** Present atom labels in readable text while mapping only their outer boundaries
 * to the authored UTF-16 offsets accepted by rangeFromOffsets. */
export function rangePickerText(children: InlineNode<true>[]) {
  type Span = { sourceFrom: number; sourceTo: number; displayFrom: number; displayTo: number }
  const spans: Span[] = []
  const text: string[] = []
  let source = '', display = ''
  function add(original: string, visible: string) {
    if (!original.length) return
    const sourceFrom = source.length, displayFrom = display.length
    source += original
    display += visible
    spans.push({ sourceFrom, sourceTo: source.length, displayFrom, displayTo: display.length })
  }
  function flushText() {
    const joined = text.join('')
    text.length = 0
    let from = 0
    // Textarea turns CRLF into LF. A break can cross two authored leaves.
    for (const match of joined.matchAll(/\r\n/g)) {
      const part = joined.slice(from, match.index)
      add(part, part.replace(/\r/g, '\n'))
      add('\r\n', '\n')
      from = match.index + 2
    }
    const part = joined.slice(from)
    add(part, part.replace(/\r/g, '\n'))
  }
  function atom(label: string) {
    flushText()
    add('\0', label.replace(/\r\n?/g, '\n'))
  }
  function append(nodes: InlineNode<true>[]) {
    for (const node of nodes) {
      if (node.type === 'ruby') atom('［' + inlineLabel(node.children) + '（' + node.reading + '）］')
      else if (node.type === 'inline_image') atom('［画像 ' + (node.alt || '') + '］')
      else if (node.type === 'inline_function') atom('［関数］')
      else if (node.type === 'inline_reference') atom('［参照］')
      else if ('children' in node) append(node.children)
      else text.push(node.text)
    }
  }
  append(children)
  flushText()
  // Check boundaries against the joined source, so a mark boundary cannot
  // split a grapheme. Keep only spans, even in a very large paragraph.
  const segments = new Intl.Segmenter('ja', { granularity: 'grapheme' }).segment(source)
  function boundary(at: number) {
    return at === source.length || segments.containing(at)?.index === at
  }
  function convert(at: number, from: 'source' | 'display') {
    const first = from === 'source' ? 'sourceFrom' : 'displayFrom'
    const last = from === 'source' ? 'sourceTo' : 'displayTo'
    const otherFirst = from === 'source' ? 'displayFrom' : 'sourceFrom'
    const otherLast = from === 'source' ? 'displayTo' : 'sourceTo'
    if (!spans.length && at === 0) return 0
    const span = spans.find(span => span[first] <= at && at <= span[last])
    if (!span) return
    if (at === span[first]) return span[otherFirst]
    if (at === span[last]) return span[otherLast]
    if (span[last] - span[first] !== span[otherLast] - span[otherFirst]) return
    return span[otherFirst] + at - span[first]
  }
  function toSource(at: number) {
    const offset = convert(at, 'display')
    return offset !== undefined && boundary(offset) ? offset : undefined
  }
  function toDisplay(at: number) {
    return boundary(at) ? convert(at, 'source') : undefined
  }
  return { display, toSource, toDisplay }
}

export function gridAreaLabel(area: GridArea) {
  return `${area.top + 1}〜${area.bottom + 1}行、${area.left + 1}〜${area.right + 1}列`
}

/** Recover coordinates only for a target already checked against this table. */
export function gridCoordinates(table: TableNode<true>, grid: TableLayout<RealTableCell<true>>, target?: ReferenceTarget): GridArea | undefined {
  if (!target || !('table' in target) || target.table !== table.header.metadata.key) return
  if (target.kind === 'row') {
    const top = table.body.rows.findIndex(row => row.key === target.keys[0])
    if (top >= 0) return { top, bottom: top + target.keys.length - 1, left: 0, right: grid.width - 1 }
    return
  }
  const key = target.kind === 'rect' ? target.owners[0]?.key : target.key
  const slot = grid.byRow.flat().find(slot => slot.cell.key === key)
  if (!slot) return
  const { row: top, col: left } = slot
  return { top, left, bottom: top + (target.kind === 'rect' ? target.height : slot.rowspan) - 1,
    right: left + (target.kind === 'rect' ? target.width : slot.colspan) - 1 }
}
