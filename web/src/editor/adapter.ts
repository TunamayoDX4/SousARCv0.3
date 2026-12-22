import { type Mark, type Node as PMNode } from 'prosemirror-model'
import { validFormula } from '../functions/formulaSpec.ts'
import type { BlockNode, EditableBody, HeadingLevel, InlineNode, SectionNode, TableRow } from '../reader/types.ts'
import { isRegion, readRegion, regionIssue } from './functionRegion.ts'
import { writableVersion } from '../migration/bodyVersion.ts'
import { schema, wrappers } from './schema.ts'
import { readImageSettings } from './imageBlock.ts'
import { checkTableStructure, makeTable, tableIndex } from './tableModel.ts'
import { encodeTableRow, layoutTableRows } from '../reader/tableGrid.ts'
import type { DocumentExport, Reference } from '../references/types.ts'
import { partialTarget, validBlockReference, validInlineReference } from './referenceSpec.ts'

const n = schema.nodes
const m = schema.marks

export function textWithBreaks(text: string, marks: readonly Mark[]): PMNode[] {
  const nodes: PMNode[] = []
  text.split('\n').forEach((line, i) => {
    if (i) nodes.push(n.hard_break.create(null, null, marks))
    if (line) nodes.push(schema.text(line, marks))
  })
  return nodes
}

export function inlineNodes(source: InlineNode<boolean>[], path: readonly Mark[] = []): PMNode[] {
  return source.flatMap((node): PMNode[] => {
    if (node.type === 'text' || node.type === 'code') {
      const marks = [...path, m.text_key.create({ key: node.key })]
      if (node.type === 'code') marks.push(m.code.create())
      return node.text ? textWithBreaks(node.text, marks) : [n.empty_inline.create({ leaf: true }, null, marks)]
    }
    if (node.type === 'inline_function') {
      if (path.length) throw new RangeError('SSDF inline functions cannot have marks')
      return [n.inline_function.create(node)]
    }
    if (node.type === 'inline_image') {
      if (path.length) throw new RangeError('SSDF inline images cannot have marks')
      return [n.inline_image.create(node)]
    }
    if (node.type === 'inline_reference') {
      if (path.length || !validInlineReference(node.ref)) throw new RangeError('Invalid SSDF inline reference')
      return [n.inline_reference.create({ key: node.key, ref: node.ref })]
    }
    if ('children' in node) {
      const { type, children, ...attrs } = node
      const mark = m[type].create({ ...attrs, depth: path.length })
      const nested = [...path, mark]
      return children.length ? inlineNodes(children, nested) : [n.empty_inline.create({ leaf: false }, null, nested)]
    }
    throw new RangeError('Unknown SSDF inline node')
  })
}

function sectionNode(node: SectionNode<boolean>, root = false) {
  const title = node.heading.title
  const heading = (root ? n.root_heading : n.heading).create({ level: node.heading.level }, title ? schema.text(title) : null)
  return (root ? n.root_section : n.section).create({ anchor: node.anchor }, [heading, ...node.children.map(blockNode)])
}

export function blockNode(node: BlockNode<boolean>): PMNode {
  switch (node.type) {
    case 'section': return sectionNode(node)
    case 'paragraph': return n.paragraph.create({ key: node.key }, inlineNodes(node.children))
    case 'collapse': case 'box': {
      const { type, children, ...attrs } = node
      return n[type].create(attrs, children.map(blockNode))
    }
    case 'quote': return n.quote.create({ key: node.key }, node.children.map(blockNode))
    case 'list': return (node.ordered ? n.ordered_list : n.bullet_list).create({ key: node.key },
      node.children.map(item => n.list_item.create({ key: item.key }, item.children.map(blockNode))))
    case 'table': {
      const { metadata, settings } = node.header
      if (settings.header_position !== undefined && !['first_row', 'first_column'].includes(settings.header_position)) {
        throw new RangeError('Invalid SSDF table header position')
      }
      const position = settings.header_position ?? 'none'
      const grid = layoutTableRows(node.body.rows, position)
      const caption = metadata.display_name === undefined ? null :
        n.caption.create(null, metadata.display_name ? schema.text(metadata.display_name) : null)
      return makeTable(metadata.key, position, caption,
        grid.byRow.map((cells, r) => n.table_row.create({ key: node.body.rows[r].key }, cells.map(({ cell }) => {
          const attrs = { key: cell.key, rowspan: cell.rowspan, colspan: cell.colspan }
          return cell.type === 'function_cell'
            ? n.function_cell.create({ ...attrs, formula: cell.formula }, n.function_value.create())
            : n.table_cell.create(attrs, inlineNodes(cell.children))
        }))),
        { tableId: metadata.id, description: metadata.description })
    }
    case 'code_block': return n.code_block.create({ key: node.key, language: node.language }, node.text ? schema.text(node.text) : null)
    case 'block_function': return n.block_function.create(node)
    case 'block_reference':
      if (!validBlockReference(node.ref)) throw new RangeError('Invalid SSDF block reference')
      return n.block_reference.create({ key: node.key, ref: node.ref })
    case 'horizontal_rule': return n.horizontal_rule.create({ key: node.key })
    case 'image': return n.image.create(node)
  }
}

export function bodyToDoc(body: EditableBody) {
  if (body.schema_version !== 9 && !writableVersion(body.schema_version)) throw new RangeError('Unsupported SSDF version')
  const doc = n.doc.create({ version: body.schema_version, metadata: body.metadata }, sectionNode(body['doc-root'], true))
  const minimum = functionInfo(doc).minimum
  if (body.schema_version < minimum) throw new RangeError(`Functions require SSDF v${minimum}`)
  const refs = referenceInfo(doc)
  if (body.schema_version < refs.minimum) throw new RangeError(`Document references require SSDF v${refs.minimum}`)
  if (refs.count > 512) throw new RangeError('Too many SSDF references')
  if ((body.metadata?.exports?.length ?? 0) > 256) throw new RangeError('Too many SSDF exports')
  return doc
}

interface ReferenceInfo {
  positions: ReadonlyMap<string, number>
  count: number
  minimum: 9 | 11 | 13 | 14 | 15
}
const referencesByDoc = new WeakMap<PMNode, ReferenceInfo>()

/** Count atoms before key repair, including duplicates in pasted slices. */
export function referenceInfo(doc: PMNode): ReferenceInfo {
  const known = referencesByDoc.get(doc)
  if (known) return known
  const positions = new Map<string, number>()
  const exports: DocumentExport[] | undefined = doc.attrs.metadata?.exports
  const info: ReferenceInfo = { positions, count: 0,
    minimum: exports?.some(item => item.target.kind === 'result') ? 14 :
      exports?.some(item => partialTarget(item.target)) ? 13 : exports ? 11 : 9 }
  doc.descendants((node, pos) => {
    // Formula inputs share the reference budget, but only standalone atoms
    // have a ReferenceView. Their positions must remain separate.
    if (isRegion(node) || node.type === n.function_cell) {
      const inputs = isRegion(node) ? readRegion(node).outputs.filter(o => o.formula.input).length :
        Number(!!node.attrs.formula?.input)
      info.count += inputs
      if (inputs) info.minimum = 15
      return
    }
    if (node.type !== n.block_reference && node.type !== n.inline_reference) return
    positions.set(node.attrs.key, pos)
    info.count++
    if (info.minimum >= 14) return
    const ref: Reference = node.attrs.ref
    if (node.type === n.inline_reference ||
        ((ref.kind === 'retrieve' || ref.kind === 'snippet') && partialTarget(ref.target))) info.minimum = 13
    else if (info.minimum === 9) info.minimum = 11
  })
  referencesByDoc.set(doc, info)
  return info
}

export function referencePositions(doc: PMNode): ReadonlyMap<string, number> {
  return referenceInfo(doc).positions
}

interface FunctionInfo {
  positions: ReadonlyMap<string, number>
  minimum: 9 | 10 | 12 | 14 | 15
}
const functionsByDoc = new WeakMap<PMNode, FunctionInfo>()

function functionInfo(doc: PMNode): FunctionInfo {
  const known = functionsByDoc.get(doc)
  if (known) return known
  const positions = new Map<string, number>()
  const info: FunctionInfo = { positions, minimum: 9 }
  doc.descendants((node, pos) => {
    if (isRegion(node)) {
      const region = readRegion(node)
      const issue = regionIssue(region)
      if (issue) throw new RangeError(issue)
      for (const output of region.outputs) positions.set(output.key, pos)
      if (region.outputs.some(output => output.formula.language_version === 4)) info.minimum = 15
      else if (info.minimum < 14) info.minimum = 14
    } else if (node.type === n.function_cell) {
      positions.set(node.attrs.key, pos + 1)
      const language = node.attrs.formula?.language_version
      if (!validFormula(node.attrs.formula)) throw new RangeError('Invalid function cell formula')
      if (language === 4) info.minimum = 15
      else if (language === 3 && info.minimum < 14) info.minimum = 14
      else if (language === 2 && info.minimum < 12) info.minimum = 12
      else if (info.minimum === 9) info.minimum = 10
    }
    return !node.isTextblock || node.type === n.paragraph
  })
  functionsByDoc.set(doc, info)
  return info
}

/** Positions of the result atoms, shared by the view and the deletion guard. */
export function functionPositions(doc: PMNode): ReadonlyMap<string, number> {
  return functionInfo(doc).positions
}

type Wrapper = Extract<InlineNode<true>, { children: unknown }>
type Style = Extract<Wrapper['type'], 'strong' | 'emphasis' | 'italic' | 'small' | 'strike'>

function readWrapper(mark: Mark): Wrapper {
  const { key, href, color, reading } = mark.attrs
  const type = mark.type.name
  switch (type) {
    case 'link': return { type, key, href, children: [] }
    case 'ruby': return { type, key, reading, children: [] }
    case 'text_color': case 'background_color': return { type, key, color, children: [] }
    default: return { type: type as Style, key, children: [] }
  }
}

export function readInline(parent: PMNode): InlineNode<true>[] {
  const result: InlineNode<true>[] = []
  let open: Wrapper[] = []
  parent.forEach(node => {
    if (node.type === n.inline_function) {
      if (parent.type !== n.paragraph || node.marks.length) throw new RangeError('Invalid inline function placement')
      open = []
      result.push({ ...readRegion(node), type: 'inline_function' })
      return
    }
    if (node.type === n.inline_reference) {
      if (node.marks.length || !validInlineReference(node.attrs.ref)) throw new RangeError('Invalid SSDF inline reference')
      open = []
      result.push({ type: 'inline_reference', key: node.attrs.key, ref: node.attrs.ref })
      return
    }
    if (node.type === n.inline_image) {
      if (node.marks.length) throw new RangeError('SSDF inline images cannot have marks')
      open = []
      result.push({ type: 'inline_image', key: node.attrs.key, ...readImageSettings(node.attrs) })
      return
    }
    let children = result
    let shared = 0
    const path = wrappers(node.marks)
    while (shared < open.length && shared < path.length && open[shared].key === path[shared].attrs.key) {
      children = open[shared++].children
    }
    open = open.slice(0, shared)
    for (const mark of path.slice(shared)) {
      const wrapper = readWrapper(mark)
      children.push(wrapper)
      open.push(wrapper)
      children = wrapper.children
    }
    if (node.isText || node.type === n.hard_break || node.attrs.leaf) {
      const key = m.text_key.isInSet(node.marks)?.attrs.key
      if (!key) throw new RangeError('Missing SSDF text identity')
      const type = m.code.isInSet(node.marks) ? 'code' : 'text'
      const text = node.textContent
      const previous = children.at(-1)
      if (previous?.type === type && previous.key === key) previous.text += text
      else children.push({ type, key, text })
    }
  })
  return result
}

function readSection(node: PMNode): SectionNode<true> {
  const heading = node.child(0)
  return { type: 'section', anchor: node.attrs.anchor,
    heading: { level: (heading.type === n.root_heading ? 1 : heading.attrs.level) as HeadingLevel, title: heading.textContent },
    children: node.children.slice(1).map(readBlock) }
}

function readBlock(node: PMNode): BlockNode<true> {
  const key: string = node.attrs.key
  switch (node.type) {
    case n.section: return readSection(node)
    case n.paragraph: return { type: 'paragraph', key, children: readInline(node) }
    case n.collapse: case n.box: {
      const { title, default_close, kind } = node.attrs
      const shared = { key, ...(title !== null && { title }), children: node.children.map(readBlock) }
      return node.type === n.collapse ? { type: 'collapse', ...shared, default_close } : { type: 'box', ...shared, kind }
    }
    case n.quote: return { type: 'quote', key, children: node.children.map(readBlock) }
    case n.bullet_list: case n.ordered_list: return { type: 'list', key, ordered: node.type === n.ordered_list,
      children: node.children.map(item => ({ type: 'list_item', key: item.attrs.key, children: item.children.map(readBlock) })) }
    case n.table: {
      checkTableStructure(node)
      const { caption, rows, grid, headerPosition } = tableIndex(node)
      const { anchor, tableId, description } = node.attrs
      const tableRows: TableRow<true>[] = rows.map((row, r) => ({
        type: 'table_row', key: row.attrs.key,
        cols: encodeTableRow<PMNode, true>(grid.byRow[r], grid.width, ({ cell, rowspan, colspan }) => {
          const attrs = { key: cell.attrs.key, ...(rowspan > 1 && { rowspan }), ...(colspan > 1 && { colspan }) }
          return cell.type === n.function_cell
            ? { type: 'function_cell', ...attrs, formula: cell.attrs.formula }
            : { type: 'table_cell', ...attrs, children: readInline(cell) }
        }),
      }))
      return { type: 'table', header: {
        metadata: { key: anchor, ...(tableId && { id: tableId }),
          ...(caption?.textContent && { display_name: caption.textContent }), ...(description && { description }) },
        settings: headerPosition === 'none' ? {} : { header_position: headerPosition },
      }, body: { rows: tableRows } }
    }
    case n.code_block: return { type: 'code_block', key, language: node.attrs.language, text: node.textContent }
    case n.block_function: return { ...readRegion(node), type: 'block_function' }
    case n.block_reference: return { type: 'block_reference', key, ref: node.attrs.ref }
    case n.horizontal_rule: return { type: 'horizontal_rule', key }
    case n.image: return { type: 'image', key, ...readImageSettings(node.attrs) }
    default: throw new RangeError('Unexpected SSDF block ' + node.type.name)
  }
}

export function docToBody(doc: PMNode): EditableBody {
  const metadata: EditableBody['metadata'] | null = doc.attrs.metadata
  const version: EditableBody['schema_version'] = doc.attrs.version
  if (version !== 9 && !writableVersion(version)) throw new RangeError('Unsupported SSDF version')
  const minimum = functionInfo(doc).minimum
  let schema_version = version < minimum ? minimum : version
  const refs = referenceInfo(doc)
  if (refs.count > 512) throw new RangeError('Too many SSDF references')
  if (schema_version < refs.minimum) schema_version = refs.minimum
  return { schema_version, 'doc-root': readSection(doc.child(0)), ...(metadata !== null && { metadata }) }
}
