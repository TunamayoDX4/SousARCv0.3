import type { BlockNode, DocumentBody, InlineNode, TableNode } from '../reader/types.ts'

/** A projection for one immutable snapshot, never part of the editable body. */
export type FormulaResult =
  | { kind: 'number' | 'text'; text: string }
  | { kind: 'inline'; children: InlineNode<boolean>[] }
  | { kind: 'blocks'; children: BlockNode<boolean>[] }
  | { kind: 'error'; start: number; end: number; message: string }
export type FormulaResults = Readonly<Record<string, FormulaResult>>
export type Evaluation = { results?: FormulaResults; failed?: boolean; languageVersion?: 1 | 2 | 3 }

export function tablesIn<K extends boolean>(body: DocumentBody<K>) {
  const tables: TableNode<K>[] = []
  function collect(block: BlockNode<K>) {
    switch (block.type) {
      case 'table': tables.push(block); break
      case 'list': for (const item of block.children) item.children.forEach(collect); break
      case 'section': case 'collapse': case 'quote': case 'box': block.children.forEach(collect)
    }
  }
  collect(body['doc-root'])
  return tables
}

export function containsFormulas(body: DocumentBody<boolean>, language?: 1 | 2 | 3) {
  return body.schema_version >= 10 && tablesIn(body).some(table =>
    table.body.rows.some(row => row.cols.some(cell => cell.type === 'function_cell'
      && (language === undefined || cell.formula.language_version === language))))
}

export function resultInlines(value?: FormulaResult): InlineNode<boolean>[] {
  if (!value || value.kind === 'error' || value.kind === 'blocks') return []
  if (value.kind === 'inline') return value.children
  return value.text ? [{ type: 'text', text: value.text }] : []
}

// Match the SSDF projection used by .text() for choosing a header name.
export function inlineLabel(nodes: InlineNode<boolean>[]): string {
  let result = ''
  let afterImage = false
  for (const node of nodes) {
    if (node.type === 'inline_function') { result += '［関数］'; afterImage = false; continue }
    if (node.type === 'inline_reference') { result += '［参照］'; afterImage = false; continue }
    const image = node.type === 'inline_image'
    const text = image ? [node.alt, node.element_description].filter(Boolean).join(' ') :
      'children' in node ? inlineLabel(node.children) : node.text
    if (!text) continue
    if ((image || afterImage) && result && !/\p{White_Space}$/u.test(result) && !/^\p{White_Space}/u.test(text)) result += ' '
    result += text
    afterImage = image
  }
  return result
}

/** Rust reports UTF-8 bytes. A textarea uses UTF-16 offsets, and the label counts visible characters. */
export function problemRange(source: string, issue: { start: number; end: number }) {
  const bytes = new TextEncoder().encode(source)
  const decode = new TextDecoder('utf-8', { ignoreBOM: true })
  const prefix = decode.decode(bytes.subarray(0, issue.start))
  const end = decode.decode(bytes.subarray(0, issue.end)).length
  const character = Array.from(new Intl.Segmenter('ja').segment(prefix)).length + 1
  return { start: prefix.length, end, character }
}
