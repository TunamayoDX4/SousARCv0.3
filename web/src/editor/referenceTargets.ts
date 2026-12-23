import { functionRegions, inlineLabel } from '../functions/values.ts'
import type { BlockNode, EditableBody, FunctionOutput } from '../reader/types.ts'
import type { ExportTarget, Reference, ReferenceTarget, ResultTarget } from '../references/types.ts'
import type { BodyFunction } from './functionRegion.ts'
import { selectCell, selectGrid } from '../references/gridTarget.ts'
import { selectRange } from '../references/rangeTarget.ts'

export const referenceLabels = { import: '輸入', retrieve: '取寄', index: '目次', snippet: 'スニペット' } as const
export const targetLabels = {
  heading: '見出しのみ', section: '節全体', table: '表全体', blocks: '連続ブロック',
  row: '表の行', rect: '表の矩形', cell: 'セル', range: '文中の範囲',
  result: '関数の出力',
} as const

type Block = BlockNode<true>
type Row = { block: Block; key: string; parent?: string; index: number; depth: number }
export type TargetIndex = ReturnType<typeof targetIndex>

function blockKey(node: Block) {
  return node.type === 'section' ? node.anchor : node.type === 'table' ? node.header.metadata.key : node.key
}

// Only authored blocks participate. A list item's children form a separate sibling sequence.
export function targetIndex(body: EditableBody) {
  const rows = new Map<string, Row>()
  const groups = new Map<string, Block[]>()
  function siblings(key: string, children: Block[], depth: number) {
    groups.set(key, children)
    children.forEach((child, index) => visit(child, index, depth, key))
  }
  function visit(block: Block, index: number, depth: number, parent?: string) {
    const key = blockKey(block)
    rows.set(key, { block, key, index, depth, parent })
    switch (block.type) {
      case 'section': case 'quote': case 'collapse': case 'box': siblings(key, block.children, depth + 1); break
      case 'list': for (const item of block.children) siblings(item.key, item.children, depth + 1)
    }
  }
  visit(body['doc-root'], 0, 0)
  const outputs = new Map<string, { region: BodyFunction; output: FunctionOutput }>()
  for (const region of functionRegions(body)) {
    for (const output of region.outputs) outputs.set(output.key, { region, output })
  }
  return { body, rows, groups, outputs }
}

export function rangeTarget(index: TargetIndex, first: string, last = first): ReferenceTarget | undefined {
  const start = index.rows.get(first), end = index.rows.get(last)
  if (!start?.parent || end?.parent !== start.parent || end.index < start.index || end.index - start.index >= 128) return
  const keys = index.groups.get(start.parent)!.slice(start.index, end.index + 1).map(blockKey)
  return { kind: 'blocks', parent: start.parent, keys }
}

export function selectedOutput(index: TargetIndex, target: ResultTarget) {
  const pair = index.outputs.get(target.output)
  return pair?.region.key === target.region ? pair.output : undefined
}

export function targetBlocks(index: TargetIndex, target: ExportTarget): Block[] | null {
  if (target.kind === 'result') {
    const output = selectedOutput(index, target)
    return output ? [{ type: 'block_function', key: target.region, outputs: [output] }] : null
  }
  if (target.kind === 'range') {
    const selected = selectRange(index.body, target)
    return selected ? [{ type: 'paragraph', key: target.parent, children: selected.inlines }] : null
  }
  if ('table' in target) {
    const table = index.rows.get(target.table)?.block
    if (table?.type !== 'table') return null
    if (target.kind !== 'cell') {
      const selected = selectGrid(table, target)
      return selected && [selected]
    }
    const cell = selectCell(table, target)
    if (!cell) return null
    // A projected formula is still evaluated against the original table and
    // identified by its owner key. A single cell needs no surrounding dummies.
    const row = table.body.rows.find(row => row.cols.includes(cell))!
    const { rowspan: _rows, colspan: _cols, ...owner } = cell
    return [{ type: 'table', header: { metadata: table.header.metadata, settings: {} },
      body: { rows: [{ ...row, cols: [owner] }] } }]
  }
  if (target.kind === 'blocks') {
    const start = index.rows.get(target.keys[0])
    if (!start || start.parent !== target.parent || !target.keys.length || target.keys.length > 128) return null
    const blocks = index.groups.get(target.parent)!.slice(start.index, start.index + target.keys.length)
    return blocks.length === target.keys.length && blocks.every((block, i) => blockKey(block) === target.keys[i]) ? blocks : null
  }
  const block = index.rows.get(target.key)?.block
  if (target.kind === 'table') return block?.type === 'table' ? [block] : null
  if (block?.type !== 'section') return null
  return target.kind === 'heading' ? [{ ...block, children: [] }] : [block]
}

export function invalidExports(body: EditableBody) {
  const definitions = body.metadata?.exports
  if (!definitions?.length) return []
  const index = targetIndex(body)
  return definitions.filter(item => !targetBlocks(index, item.target))
}

function blockTitle(block: Block): string {
  switch (block.type) {
    case 'section': return 'H' + block.heading.level + '　' + block.heading.title
    case 'table': return '表　' + (block.header.metadata.display_name || block.header.metadata.id || block.body.rows.length + '行')
    case 'paragraph': return inlineLabel(block.children) || '空の段落'
    case 'quote': return '引用'
    case 'collapse': return block.title || '折りたたみ'
    case 'box': return block.title || '囲み枠'
    case 'image': return block.alt || '画像'
    case 'code_block': return 'コード　' + block.text
    case 'horizontal_rule': return '水平線'
    case 'list': return 'リスト'
    case 'block_function': return block.name || 'ブロック関数'
    case 'block_reference': return referenceLabels[block.ref.kind]
  }
}

export function rowLabel({ block, depth, key }: Row) {
  const label = blockTitle(block).trim().replace(/\s+/g, ' ')
  return '　'.repeat(Math.min(5, depth)) + (label.length > 48 ? label.slice(0, 48) + '…' : label) + ' · ' + key
}

export function sourceAnchor(ref: Reference): string | null {
  if (ref.kind !== 'retrieve' && ref.kind !== 'snippet') return null
  const { target } = ref
  if (!target || target.kind === 'blocks' || target.kind === 'range') return null
  return 'table' in target ? target.table : target.key
}
