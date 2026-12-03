import { type Mark, type Node as PMNode } from 'prosemirror-model'
import type { BlockNode, EditableBody, HeadingLevel, InlineNode, SectionNode, TableRow } from '../reader/types.ts'
import { schema, wrappers } from './schema.ts'

const n = schema.nodes
const m = schema.marks

function inlineNodes(source: InlineNode<true>[], path: readonly Mark[] = []): PMNode[] {
  return source.flatMap((node): PMNode[] => {
    if (node.type === 'text' || node.type === 'code') {
      const marks = [...path, m.text_key.create({ key: node.key })]
      if (node.type === 'code') marks.push(m.code.create())
      return [node.text ? schema.text(node.text, marks) : n.empty_inline.create({ leaf: true }, null, marks)]
    }
    if ('children' in node) {
      const mark = m[node.type].create({ key: node.key, depth: path.length, href: node.type === 'link' ? node.href : undefined })
      const nested = [...path, mark]
      return node.children.length ? inlineNodes(node.children, nested) : [n.empty_inline.create({ leaf: false }, null, nested)]
    }
    throw new RangeError('Unknown SSDF inline node')
  })
}

function sectionNode(node: SectionNode<true>, root = false) {
  const title = node.heading.title
  const heading = (root ? n.root_heading : n.heading).create({ level: node.heading.level }, title ? schema.text(title) : null)
  return (root ? n.root_section : n.section).create({ anchor: node.anchor }, [heading, ...node.children.map(blockNode)])
}

// The two row groups make <caption>, <thead> and <tbody> editable with native table semantics.
// SSDF stores header flags per cell. Only a complete first header row becomes a column header group.
export function makeTable(anchor: string | null, caption: PMNode | null, rows: PMNode[]): PMNode {
  const hasHead = rows[0]?.childCount > 0 && rows[0].children.every(cell => cell.type === n.table_header)
  const scoped = rows.map((row, index) => {
    const scope = index === 0 && hasHead ? 'col' : 'row'
    if (row.children.every(cell => cell.type !== n.table_header || cell.attrs.scope === scope)) return row
    return n.table_row.create(row.attrs, row.children.map(cell => cell.type === n.table_header
      ? cell.type.create({ ...cell.attrs, scope }, cell.content) : cell))
  })
  const groups = hasHead ? [n.table_head.create(null, scoped[0]), n.table_body.create(null, scoped.slice(1))]
    : [n.table_body.create(null, scoped)]
  return n.table.create({ anchor }, caption ? [caption, ...groups] : groups)
}

export function tableParts(table: PMNode) {
  const caption = table.firstChild?.type === n.caption ? table.firstChild : null
  return { caption, rows: table.children.filter(child => child !== caption).flatMap(group => group.children) }
}

function blockNode(node: BlockNode<true>): PMNode {
  switch (node.type) {
    case 'section': return sectionNode(node)
    case 'paragraph': return n.paragraph.create({ key: node.key }, inlineNodes(node.children))
    case 'quote': return n.quote.create({ key: node.key }, node.children.map(blockNode))
    case 'list': return (node.ordered ? n.ordered_list : n.bullet_list).create({ key: node.key },
      node.children.map(item => n.list_item.create({ key: item.key }, item.children.map(blockNode))))
    case 'table': return makeTable(node.anchor, node.caption === undefined ? null :
      n.caption.create(null, node.caption ? schema.text(node.caption) : null),
      node.children.map(row => n.table_row.create({ key: row.key }, row.children.map(cell =>
        (cell.header ? n.table_header : n.table_cell).create({ key: cell.key }, inlineNodes(cell.children))))))
    case 'code_block': return n.code_block.create({ key: node.key, language: node.language }, node.text ? schema.text(node.text) : null)
  }
}

export function bodyToDoc(body: EditableBody) {
  return n.doc.create({ version: body.schema_version }, sectionNode(body['doc-root'], true))
}

type Wrapper = Extract<InlineNode<true>, { children: unknown }>
type Style = Exclude<Wrapper['type'], 'link'>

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
      const key: string = mark.attrs.key
      const wrapper: Wrapper = mark.type === m.link ? { type: 'link', key, href: mark.attrs.href, children: [] }
        : { type: mark.type.name as Style, key, children: [] }
      children.push(wrapper)
      open.push(wrapper)
      children = wrapper.children
    }
    if (node.isText || node.attrs.leaf) {
      const key = m.text_key.isInSet(node.marks)?.attrs.key
      if (!key) throw new RangeError('Missing SSDF text identity')
      children.push({ type: m.code.isInSet(node.marks) ? 'code' : 'text', key, text: node.text ?? '' })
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
    ({ type: 'table_cell', key: cell.attrs.key, header: cell.type === n.table_header, children: readInline(cell) })) }
}

function readBlock(node: PMNode): BlockNode<true> {
  const key: string = node.attrs.key
  switch (node.type) {
    case n.section: return readSection(node)
    case n.paragraph: return { type: 'paragraph', key, children: readInline(node) }
    case n.quote: return { type: 'quote', key, children: node.children.map(readBlock) }
    case n.bullet_list: case n.ordered_list: return { type: 'list', key, ordered: node.type === n.ordered_list,
      children: node.children.map(item => ({ type: 'list_item', key: item.attrs.key, children: item.children.map(readBlock) })) }
    case n.table: {
      const { caption, rows } = tableParts(node)
      return { type: 'table', anchor: node.attrs.anchor, ...(caption && { caption: caption.textContent }), children: rows.map(readRow) }
    }
    case n.code_block: return { type: 'code_block', key, language: node.attrs.language, text: node.textContent }
    default: throw new RangeError('Unexpected SSDF block ' + node.type.name)
  }
}

export function docToBody(doc: PMNode): EditableBody {
  let version: EditableBody['schema_version'] = doc.attrs.version
  if (version < 3) doc.descendants(node => {
    if (version === 3) return false
    const { marks } = node
    if (m.italic.isInSet(marks) || m.small.isInSet(marks) || m.strike.isInSet(marks)) version = 3
    else if (version === 1 && (node.type === n.code_block || m.link.isInSet(marks))) version = 2
  })
  return { schema_version: version, 'doc-root': readSection(doc.child(0)) }
}
