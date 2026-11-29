import { fetchJson, readArray, readObject, readString, readText } from './json.ts'
import type {
  BlockNode, DocumentBody, HeadingLevel, InlineNode, ListItemNode, SectionNode,
  TableCellNode, TableRowNode,
} from './types.ts'

type NodeParser<T> = (value: unknown, location: string) => T

function children<T>(node: Record<string, unknown>, location: string, parse: NodeParser<T>): T[] {
  return readArray(node.children, `${location}.children`).map((child, index) =>
    parse(child, `${location}.children[${index}]`),
  )
}

function readBoolean(value: unknown, location: string): boolean {
  if (typeof value !== 'boolean') throw new Error(`「${location}」には真偽値が必要です。`)
  return value
}

function unsupported(type: unknown, location: string): never {
  throw new Error(`「${location}.type」の種類「${String(type)}」には対応していません。`)
}

function parseInline(value: unknown, location: string): InlineNode {
  const node = readObject(value, location)
  switch (node.type) {
    case 'text':
    case 'code':
      return { type: node.type, text: readText(node.text, `${location}.text`) }
    case 'strong':
    case 'emphasis':
      return { type: node.type, children: children(node, location, parseInline) }
    default:
      return unsupported(node.type, location)
  }
}

function parseSection(value: unknown, location: string): SectionNode {
  const node = readObject(value, location)
  if (node.type !== 'section') return unsupported(node.type, location)
  const heading = readObject(node.heading, `${location}.heading`)
  const level = heading.level
  if (typeof level !== 'number' || !Number.isInteger(level) || level < 1 || level > 6) {
    throw new Error(`「${location}.heading.level」には1〜6の整数が必要です。`)
  }
  return {
    type: 'section',
    heading: {
      level: level as HeadingLevel,
      title: readString(heading.title, `${location}.heading.title`),
    },
    children: children(node, location, parseBlock),
  }
}

function parseItem(value: unknown, location: string): ListItemNode {
  const node = readObject(value, location)
  if (node.type !== 'list_item') return unsupported(node.type, location)
  return { type: 'list_item', children: children(node, location, parseBlock) }
}

function parseCell(value: unknown, location: string): TableCellNode {
  const node = readObject(value, location)
  if (node.type !== 'table_cell') return unsupported(node.type, location)
  return {
    type: 'table_cell',
    header: node.header === undefined ? false : readBoolean(node.header, `${location}.header`),
    children: children(node, location, parseInline),
  }
}

function parseRow(value: unknown, location: string): TableRowNode {
  const node = readObject(value, location)
  if (node.type !== 'table_row') return unsupported(node.type, location)
  return { type: 'table_row', children: children(node, location, parseCell) }
}

function parseBlock(value: unknown, location: string): BlockNode {
  const node = readObject(value, location)
  switch (node.type) {
    case 'section':
      return parseSection(node, location)
    case 'paragraph':
      return { type: 'paragraph', children: children(node, location, parseInline) }
    case 'quote':
      return { type: 'quote', children: children(node, location, parseBlock) }
    case 'list':
      return {
        type: 'list',
        ordered: readBoolean(node.ordered, `${location}.ordered`),
        children: children(node, location, parseItem),
      }
    case 'table':
      return {
        type: 'table',
        ...(node.caption === undefined ? {} : { caption: readString(node.caption, `${location}.caption`) }),
        children: children(node, location, parseRow),
      }
    default:
      return unsupported(node.type, location)
  }
}

// Format admission is separate from transport so a future MsgPack decoder can use it too.
export function parseDocument(value: unknown, location = 'document'): DocumentBody {
  const body = readObject(value, location)
  if (body.schema_version !== 1) {
    throw new Error(`「${location}.schema_version」のバージョン「${String(body.schema_version)}」には対応していません。`)
  }
  const root = parseSection(body['doc-root'], `${location}.doc-root`)
  if (root.heading.level !== 1) {
    throw new Error(`「${location}.doc-root.heading.level」には1が必要です。`)
  }
  return { schema_version: 1, 'doc-root': root }
}

export async function loadDocument(
  assetUrls: Record<string, string>,
  path: string,
  signal?: AbortSignal,
): Promise<DocumentBody> {
  return parseDocument(await fetchJson(assetUrls, path, signal), path)
}
