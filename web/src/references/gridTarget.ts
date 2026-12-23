import { readAnchor } from '../reader/documentLink.ts'
import { encodeTableRow, layoutTableRows, validTableSpan, type TableLayout, type TableSlot } from '../reader/tableGrid.ts'
import type { RealTableCell, TableNode } from '../reader/types.ts'
import type { CellTarget, OwnerCell, RectTarget, RowTarget } from './types.ts'

type Table = TableNode<true>
type Cell = RealTableCell<true>
type Grid = TableLayout<Cell>
type Slot = TableSlot<Cell>
type GridTarget = RowTarget | RectTarget | CellTarget
const limit = 65_536

/** Zero-based, inclusive, including the header axis. */
export type GridArea = { top: number; left: number; bottom: number; right: number }
/** Show area and ask for confirmation before accepting an expanded target. */
export type GridProposal<T extends RowTarget | RectTarget> = { area: GridArea; expanded: boolean; target: T }

function addKey(seen: Set<string>, key: unknown) {
  if (typeof key !== 'string' || !readAnchor('#' + key) || seen.has(key)) return false
  seen.add(key)
  return true
}

function fields<K extends string>(value: unknown, names: K[]): value is Record<K, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value) &&
    Object.keys(value).length === names.length && names.every(name => Object.hasOwn(value, name))
}

function positive(n: unknown): n is number {
  return typeof n === 'number' && Number.isSafeInteger(n) && n > 0
}

/** Check a persisted target without fetching the table. */
export function validGridTarget(value: unknown): value is GridTarget {
  if (!value || typeof value !== 'object' || !('kind' in value) || !('table' in value)) return false
  const seen = new Set<string>()
  if (!addKey(seen, value.table)) return false
  if (value.kind === 'cell') return fields(value, ['kind', 'table', 'key']) && addKey(seen, value.key)
  if (value.kind === 'row') {
    if (!fields(value, ['kind', 'table', 'keys']) || !Array.isArray(value.keys) ||
        !value.keys.length || value.keys.length > limit) return false
    for (const key of value.keys) if (!addKey(seen, key)) return false
    return true
  }
  if (value.kind !== 'rect' || !fields(value, ['kind', 'table', 'width', 'height', 'owners'])) return false
  const { width, height, owners } = value
  if (!positive(width) || !positive(height) || width * height > limit ||
      !Array.isArray(owners) || !owners.length || owners.length > width * height) return false
  const covered = new Uint8Array(width * height)
  let previous = -1
  for (const owner of owners) {
    if (!fields(owner, ['key', 'row', 'col', 'rowspan', 'colspan']) || !addKey(seen, owner.key)) return false
    const { row, col, rowspan, colspan } = owner
    if (!(row === 0 || positive(row)) || !(col === 0 || positive(col)) ||
        !positive(rowspan) || !positive(colspan) || !validTableSpan(rowspan, colspan) ||
        row + rowspan > height || col + colspan > width || row * width + col <= previous) return false
    previous = row * width + col
    for (let r = row; r < row + rowspan; r++) {
      for (let c = col; c < col + colspan; c++) {
        if (covered[r * width + c]) return false
        covered[r * width + c] = 1
      }
    }
  }
  return !covered.includes(0)
}

function layout(table: Table): Grid | null {
  if (table.type !== 'table') return null
  const seen = new Set<string>()
  if (!addKey(seen, table.header.metadata.key)) return null
  let grid: Grid
  try {
    grid = layoutTableRows(table.body.rows, table.header.settings.header_position)
  } catch (error) {
    if (error instanceof RangeError) return null
    throw error
  }
  for (const [r, slots] of grid.byRow.entries()) {
    if (!addKey(seen, table.body.rows[r].key)) return null
    for (const slot of slots) if (!addKey(seen, slot.cell.key)) return null
  }
  return grid
}

function fits(grid: Grid, { top, left, bottom, right }: GridArea) {
  return [top, left, bottom, right].every(Number.isSafeInteger) &&
    top >= 0 && top <= bottom && bottom < grid.height && left >= 0 && left <= right && right < grid.width &&
    (bottom - top + 1) * (right - left + 1) <= limit
}

// Growing one edge can expose a merge on another edge. Process the four
// intersection conditions once per merge, even for long chains of spans.
function expand(grid: Grid, request: GridArea) {
  if (!fits(grid, request)) return null
  const area = { ...request }
  const merges: { slot: Slot; hits: number }[] = []
  for (const row of grid.byRow) {
    for (const slot of row) {
      if (slot.rowspan > 1 || slot.colspan > 1) merges.push({ slot, hits: 0 })
    }
  }
  function edge(distance: (slot: Slot) => number, bound: () => number) {
    const queue = merges.slice().sort((a, b) => distance(b.slot) - distance(a.slot))
    return () => {
      while (queue.length && distance(queue[queue.length - 1].slot) <= bound()) {
        const merge = queue.pop()!
        if (++merge.hits !== 4) continue
        const { row, col, rowspan, colspan } = merge.slot
        area.top = Math.min(area.top, row)
        area.left = Math.min(area.left, col)
        area.bottom = Math.max(area.bottom, row + rowspan - 1)
        area.right = Math.max(area.right, col + colspan - 1)
      }
    }
  }
  const edges = [
    edge(s => s.row, () => area.bottom),
    edge(s => s.col, () => area.right),
    edge(s => 1 - s.row - s.rowspan, () => -area.top),
    edge(s => 1 - s.col - s.colspan, () => -area.left),
  ]
  let expanded = false
  for (;;) {
    const { top, left, bottom, right } = area
    for (const step of edges) step()
    if (top === area.top && left === area.left && bottom === area.bottom && right === area.right) return { area, expanded }
    if (!fits(grid, area)) return null
    expanded = true
  }
}

export function rowTarget(table: Table, top: number, bottom = top): GridProposal<RowTarget> | null {
  const grid = layout(table)
  if (!grid) return null
  const proposal = expand(grid, { top, bottom, left: 0, right: grid.width - 1 })
  if (!proposal) return null
  const keys = table.body.rows.slice(proposal.area.top, proposal.area.bottom + 1).map(row => row.key)
  return { ...proposal, target: { kind: 'row', table: table.header.metadata.key, keys } }
}

function localRows(grid: Grid, { top, left, bottom, right }: GridArea) {
  return grid.byRow.slice(top, bottom + 1).map(slots => slots
    .filter(s => left <= s.col && s.col <= right)
    .map(s => ({ ...s, row: s.row - top, col: s.col - left })))
}

export function rectTarget(table: Table, request: GridArea): GridProposal<RectTarget> | null {
  const grid = layout(table)
  if (!grid) return null
  const proposal = expand(grid, request)
  if (!proposal) return null
  const { top, left, bottom, right } = proposal.area
  const owners: OwnerCell[] = localRows(grid, proposal.area).flatMap(row =>
    row.map(({ cell, row, col, rowspan, colspan }) => ({ key: cell.key, row, col, rowspan, colspan })))
  return { ...proposal, target: { kind: 'rect', table: table.header.metadata.key,
    width: right - left + 1, height: bottom - top + 1, owners } }
}

export function cellTarget(table: Table, row: number, col: number): CellTarget | null {
  const slot = layout(table)?.at(row, col)
  return slot ? { kind: 'cell', table: table.header.metadata.key, key: slot.cell.key } : null
}

function find(grid: Grid, key: string) {
  for (const row of grid.byRow) {
    const slot = row.find(s => s.cell.key === key)
    if (slot) return slot
  }
  return undefined
}

export function selectCell(table: Table, target: CellTarget): Cell | null {
  if (!validGridTarget(target) || target.kind !== 'cell' || target.table !== table.header.metadata.key) return null
  const grid = layout(table)
  return grid ? find(grid, target.key)?.cell ?? null : null
}

/** Recheck the exact footprint. Never implicitly expand an existing selection. */
export function selectGrid(table: Table, target: RowTarget | RectTarget): Table | null {
  if (!validGridTarget(target) || target.table !== table.header.metadata.key) return null
  const grid = layout(table)
  if (!grid) return null
  const rows = table.body.rows
  let area: GridArea
  if (target.kind === 'row') {
    const top = rows.findIndex(row => row.key === target.keys[0])
    if (top < 0 || !target.keys.every((key, i) => rows[top + i]?.key === key)) return null
    area = { top, left: 0, bottom: top + target.keys.length - 1, right: grid.width - 1 }
  } else if (target.kind === 'rect') {
    const start = find(grid, target.owners[0].key)
    if (!start) return null
    area = { top: start.row, left: start.col, bottom: start.row + target.height - 1, right: start.col + target.width - 1 }
  } else return null
  if (!fits(grid, area)) return null
  const { top, left, bottom, right } = area
  const width = right - left + 1, height = bottom - top + 1
  const local = localRows(grid, area)
  let covered = 0, index = 0
  for (const slots of local) {
    for (const { cell, row, col, rowspan, colspan } of slots) {
      if (row + rowspan > height || col + colspan > width) return null
      if (target.kind === 'rect') {
        const o = target.owners[index++]
        if (!o || o.key !== cell.key || o.row !== row || o.col !== col ||
            o.rowspan !== rowspan || o.colspan !== colspan) return null
      }
      covered += rowspan * colspan
    }
  }
  if (covered !== width * height) return null
  const { metadata, settings } = table.header
  const pos = settings.header_position
  const retain = pos === 'first_row' ? top === 0 : pos === 'first_column' && left === 0
  return {
    type: 'table', header: { metadata, settings: retain ? settings : {} },
    body: { rows: local.map((slots, i) => ({
      ...rows[top + i], cols: encodeTableRow<Cell, true>(slots, width, slot => slot.cell),
    })) },
  }
}
