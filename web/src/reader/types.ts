import type { ImageSettings } from '../images/types.ts'
import type { DocumentExport, ReferenceNode, InlineReferenceNode } from '../references/types.ts'

export interface Workshop {
  key: string
  id: string
  title: string
}

export interface Entry {
  key: string
  kind: 'book' | 'page' | 'tag'
  id: string | null
  title: string
  parent: string | null
  workshop: string | null
  scope: 'global' | 'workshop' | 'book' | null
}

export interface DocumentDescriptions {
  short_summary?: string | null
  overview_markdown?: string | null
}

export interface DocumentHeader extends DocumentDescriptions {
  entry: Entry
  breadcrumbs: { segment: string; entry: Entry | null }[]
  tags: Entry[]
  can_create_child_page: boolean
  can_update_document: boolean
  summary: string | null
}

export interface Tree {
  workshop: Workshop
  entries: Entry[]
  order_versions?: { parent: string | null; kind: Entry['kind']; revision: string }[]
}

export interface ReorderEntries {
  source_key: string
  anchor_key: string
  placement: 'before' | 'after'
  base_revision: string
}

export interface MovePage {
  source_key: string
  source_parent_key: string
  destination_parent_key: string
  anchor_key: string | null
  placement: 'before' | 'after' | 'last'
  source_revision: string
  destination_revision: string
}

export interface MoveEntrySource {
  source_key: string
  source_parent_key: string | null
  source_revision: string
}

export interface MoveEntries {
  entries: MoveEntrySource[]
  destination_parent_key: string | null
  destination_revision: string
  placement: MovePage['placement']
  anchor_key: string | null
}

export interface SuspendedTag {
  page_key: string
  tag_key: string
}

export interface MovePageReceipt {
  suspended_tags: SuspendedTag[]
}

export interface MovePageConflict {
  conflicts: { id: string }[]
}

export type TreeMove = ReorderEntries | MovePage | MoveEntries

export interface Hit {
  entry: Entry
  field: 'title' | 'id' | 'summary' | 'overview' | 'heading' | 'body' | 'table'
  anchor: string | null
  snippet: string
}

export type HeadingLevel = 1 | 2 | 3 | 4 | 5 | 6
type Key<K extends boolean> = K extends true ? { key: string } : { key?: string }

export const boxLabels = {
  plain: '通常', note: '補足', tip: 'ヒント', important: '重要', warning: '警告', caution: '注意',
} as const
export type BoxKind = keyof typeof boxLabels

export type TextInlineNode<K extends boolean = false> = Key<K> & (
  | { type: 'text' | 'code'; text: string }
  | { type: 'strong' | 'emphasis' | 'italic' | 'small' | 'strike'; children: TextInlineNode<K>[] }
  | { type: 'ruby'; reading: string; children: TextInlineNode<K>[] }
  | { type: 'text_color' | 'background_color'; color: string; children: TextInlineNode<K>[] }
  | { type: 'link'; href: string; children: TextInlineNode<K>[] }
)

// Only a paragraph or a table cell can contain an inline image.
export type InlineNode<K extends boolean = false> =
  | TextInlineNode<K>
  | InlineReferenceNode
  | InlineFunction
  | (Key<K> & { type: 'inline_image' } & ImageSettings)

export type SectionNode<K extends boolean = false> = {
  type: 'section'
  anchor: string
  heading: { level: HeadingLevel; title: string }
  children: BlockNode<K>[]
}

export type HeaderPosition = 'first_row' | 'first_column' | 'none'
export interface TableMetadata {
  key: string
  id?: string
  display_name?: string
  description?: string
}
export interface TableSettings { header_position?: Exclude<HeaderPosition, 'none'> }
export interface TableHeader { metadata: TableMetadata; settings: TableSettings }
export type TableCell<K extends boolean = false> = Key<K> & {
  type: 'table_cell'; rowspan?: number; colspan?: number; children: InlineNode<K>[]
}
export interface CellFormula { language_version: 1 | 2 | 3 | 4; source: string; input?: InlineReferenceNode['ref'] }
export type OutputKind = 'number' | 'text' | 'inline' | 'blocks'
export type FunctionOutput = { key: string; name?: string; kind: OutputKind; formula: CellFormula }
export type FunctionRegion = { key: string; name?: string; outputs: FunctionOutput[] }
export type InlineFunction = FunctionRegion & { type: 'inline_function' }
export type BlockFunction = FunctionRegion & { type: 'block_function' }
export type FunctionCell = {
  type: 'function_cell'; key: string; rowspan?: number; colspan?: number; formula: CellFormula
}
export type RealTableCell<K extends boolean = false> = TableCell<K> | FunctionCell
export type TableCellHandle<K extends boolean = false> = RealTableCell<K> | { type: 'dummy'; count: number }
export type TableRow<K extends boolean = false> = Key<K> & { type: 'table_row'; cols: TableCellHandle<K>[] }
export interface TableBody<K extends boolean = false> { rows: TableRow<K>[] }
export type TableNode<K extends boolean = false> = { type: 'table'; header: TableHeader; body: TableBody<K> }

export type BlockNode<K extends boolean = false> =
  | SectionNode<K>
  | ReferenceNode
  | BlockFunction
  | (Key<K> & { type: 'paragraph'; children: InlineNode<K>[] })
  | (Key<K> & { type: 'collapse'; title?: string; default_close: boolean; children: BlockNode<K>[] })
  | (Key<K> & { type: 'box'; title?: string; kind: BoxKind; children: BlockNode<K>[] })
  | (Key<K> & { type: 'quote'; children: BlockNode<K>[] })
  | (Key<K> & { type: 'list'; ordered: boolean; children: (Key<K> & { type: 'list_item'; children: BlockNode<K>[] })[] })
  | TableNode<K>
  | (Key<K> & { type: 'code_block'; language: string; text: string })
  | (Key<K> & { type: 'horizontal_rule' })
  | (Key<K> & { type: 'image' } & ImageSettings)

export interface DocumentLink { href: string; label?: string }

export interface DocumentBody<K extends boolean = false> {
  schema_version: 9 | 10 | 11 | 12 | 13 | 14 | 15
  'doc-root': SectionNode<K>
  metadata?: { links?: DocumentLink[]; exports?: DocumentExport[] }
}

export type EditableBody = DocumentBody<true>
export interface EditSnapshot extends DocumentDescriptions { entry: Entry; revision: string; body: EditableBody | null; tags?: Entry[] }
export interface SaveReceipt { entry: Entry; revision: string }
export type EditorTarget = { mode: 'create' | 'update'; sessionId: string; entry: Entry }
