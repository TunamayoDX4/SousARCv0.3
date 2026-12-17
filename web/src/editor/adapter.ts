import { type Mark, type Node as PMNode } from 'prosemirror-model'
import type { BlockNode, EditableBody, HeadingLevel, InlineNode, SectionNode, TableRow } from '../reader/types.ts'
import { schema, wrappers } from './schema.ts'
import { readImageSettings } from './imageBlock.ts'
import { checkTableStructure, makeTable, tableParts } from './tableModel.ts'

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

function inlineNodes(source: InlineNode<true>[], path: readonly Mark[] = []): PMNode[] {
  return source.flatMap((node): PMNode[] => {
    if (node.type === 'text' || node.type === 'code') {
      const marks = [...path, m.text_key.create({ key: node.key })]
      if (node.type === 'code') marks.push(m.code.create())
      return node.text ? textWithBreaks(node.text, marks) : [n.empty_inline.create({ leaf: true }, null, marks)]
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

function sectionNode(node: SectionNode<true>, root = false) {
  const title = node.heading.title
  const heading = (root ? n.root_heading : n.heading).create({ level: node.heading.level }, title ? schema.text(title) : null)
  return (root ? n.root_section : n.section).create({ anchor: node.anchor }, [heading, ...node.children.map(blockNode)])
}

function blockNode(node: BlockNode<true>): PMNode {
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
    case 'table': return makeTable(node.anchor, node.header_position, node.caption === undefined ? null :
      n.caption.create(null, node.caption ? schema.text(node.caption) : null),
      node.children.map(row => n.table_row.create({ key: row.key }, row.children.map(cell =>
        n.table_cell.create({ key: cell.key, rowspan: cell.rowspan, colspan: cell.colspan }, inlineNodes(cell.children))))))
    case 'code_block': return n.code_block.create({ key: node.key, language: node.language }, node.text ? schema.text(node.text) : null)
    case 'horizontal_rule': return n.horizontal_rule.create({ key: node.key })
    case 'image': return n.image.create(node)
  }
}

export function bodyToDoc(body: EditableBody) {
  return n.doc.create({ version: body.schema_version, metadata: body.metadata }, sectionNode(body['doc-root'], true))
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

function readInline(parent: PMNode): InlineNode<true>[] {
  const result: InlineNode<true>[] = []
  let open: Wrapper[] = []
  parent.forEach(node => {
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

function readRow(row: PMNode): TableRow<true> {
  return { type: 'table_row', key: row.attrs.key, children: row.children.map(cell =>
    ({ type: 'table_cell', key: cell.attrs.key, ...(cell.attrs.rowspan > 1 && { rowspan: cell.attrs.rowspan }),
      ...(cell.attrs.colspan > 1 && { colspan: cell.attrs.colspan }), children: readInline(cell) })) }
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
      const { caption, rows } = tableParts(node)
      checkTableStructure(node)
      return { type: 'table', anchor: node.attrs.anchor, header_position: node.attrs.headerPosition, ...(caption && { caption: caption.textContent }), children: rows.map(readRow) }
    }
    case n.code_block: return { type: 'code_block', key, language: node.attrs.language, text: node.textContent }
    case n.horizontal_rule: return { type: 'horizontal_rule', key }
    case n.image: return { type: 'image', key, ...readImageSettings(node.attrs) }
    default: throw new RangeError('Unexpected SSDF block ' + node.type.name)
  }
}

export function docToBody(doc: PMNode): EditableBody {
  let version: EditableBody['schema_version'] = doc.attrs.version
  const metadata: EditableBody['metadata'] | null = doc.attrs.metadata
  if (metadata !== null && version < 5) version = 5
  if (version < 8) doc.descendants(node => {
    if (version === 8) return false
    if (node.type === n.image) { version = 8; return false }
    const { marks } = node
    if (version < 7 && (node.type === n.collapse || node.type === n.box || m.ruby.isInSet(marks) ||
        m.text_color.isInSet(marks) || m.background_color.isInSet(marks))) version = 7
    if (version < 6 && node.type === n.horizontal_rule) version = 6
    if (version < 4 && node.type === n.table) version = 4
    if (version < 3 && (m.italic.isInSet(marks) || m.small.isInSet(marks) || m.strike.isInSet(marks))) version = 3
    else if (version === 1 && (node.type === n.code_block || m.link.isInSet(marks))) version = 2
  })
  return { schema_version: version, 'doc-root': readSection(doc.child(0)), ...(metadata !== null && { metadata }) }
}
