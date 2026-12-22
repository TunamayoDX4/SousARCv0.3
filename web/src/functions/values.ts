import type { BlockFunction, BlockNode, DocumentBody, InlineFunction, InlineNode, TableNode } from '../reader/types.ts'

/** A projection for one immutable snapshot, never part of the editable body. */
export type FormulaResult =
  | { kind: 'number' | 'text'; text: string }
  | { kind: 'inline'; children: InlineNode<boolean>[] }
  | { kind: 'blocks'; children: BlockNode<boolean>[] }
  | { kind: 'error'; start: number; end: number; message: string }
export type FormulaResults = Readonly<Record<string, FormulaResult>>
export type Evaluation = { results?: FormulaResults; failed?: boolean; languageVersion?: 1 | 2 | 3 | 4 }

// Only inspect authored nodes. Tables and lists returned from a calculation
// never become new sources or definitions for another expression.
function* sources<K extends boolean>(block: BlockNode<K>, paths?: Map<string, string>, section = ''):
  Generator<TableNode<K> | BlockFunction | InlineFunction> {
  switch (block.type) {
    case 'table': yield block; break
    case 'block_function':
      paths?.set(block.key, section)
      yield block
      break
    case 'paragraph':
      for (const node of block.children) if (node.type === 'inline_function') {
        paths?.set(node.key, section)
        yield node
      }
      break
    case 'list':
      for (const item of block.children) for (const child of item.children) yield* sources(child, paths, section)
      break
    case 'section': case 'collapse': case 'quote': case 'box':
      if (paths && block.type === 'section') section = section ? section + ' › ' + block.heading.title : block.heading.title
      for (const child of block.children) yield* sources(child, paths, section)
  }
}

export function tablesIn<K extends boolean>(body: DocumentBody<K>) {
  const tables: TableNode<K>[] = []
  for (const node of sources(body['doc-root'])) if (node.type === 'table') tables.push(node)
  return tables
}

export function functionRegions(body: DocumentBody<boolean>, paths?: Map<string, string>) {
  const regions: (InlineFunction | BlockFunction)[] = []
  for (const node of sources(body['doc-root'], paths)) if (node.type !== 'table') regions.push(node)
  return regions
}

/** A short display label for the picker only. This text never enters a formula. */
export function outputSample(result?: FormulaResult) {
  if (!result) return '計算中…'
  if (result.kind === 'error') return '計算エラー'
  if (result.kind === 'blocks') {
    const [first] = result.children
    return first?.type === 'list' && result.children.length === 1
      ? first.children.length + '項目' : result.children.length + 'ブロック'
  }
  const text = result.kind === 'inline' ? inlineLabel(result.children) : result.text
  const short = Array.from(text.trim().replace(/\s+/gu, ' ').slice(0, 82))
  return short.length > 40 ? short.slice(0, 40).join('') + '…' : short.join('') || '空欄'
}

export function containsFormulas(body: DocumentBody<boolean>, language?: 1 | 2 | 3 | 4) {
  if (body.schema_version < 10) return false
  for (const node of sources(body['doc-root'])) {
    if (node.type === 'table') {
      if (node.body.rows.some(row => row.cols.some(cell => cell.type === 'function_cell'
        && (language === undefined || cell.formula.language_version === language)))) return true
    } else if (node.outputs.some(output => language === undefined || output.formula.language_version === language)) return true
  }
  return false
}

// Without the referenced documents even a local formula may depend on
// an unresolved cell or another output, including via a fallback branch.
export function hasExternalFormulaInputs(body: DocumentBody<boolean>) {
  if (body.schema_version < 13) return false
  for (const node of sources(body['doc-root'])) {
    if (node.type !== 'table') {
      if (node.outputs.some(output => output.formula.input)) return true
      continue
    }
    for (const row of node.body.rows) for (const cell of row.cols) {
      if (cell.type === 'function_cell' && cell.formula.input) return true
      if (cell.type === 'table_cell' && cell.children.some(child => child.type === 'inline_reference')) return true
    }
  }
  return false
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
