export interface WorkshopInfo {
  workshop_id: string
  workshop_title: string
  books: string[]
}

export interface PageDocument {
  page_title: string
  page_id: string
  page_uuid: string
  summary?: string
  body_path?: string
  child_pages: PageDocument[]
}

export interface BookTag {
  tag_title: string
  tag_id: string
  summary?: string
}

export interface BookDocument {
  book_title: string
  book_id: string
  book_uuid: string
  summary?: string
  body_path?: string
  child_pages: PageDocument[]
  'book-tags': BookTag[]
}

export interface WorkshopDocuments {
  workshop: WorkshopInfo
  books: BookDocument[]
}

export interface DocumentTarget {
  key: string
  id: string
  title: string
  bodyPath?: string
}

export type HeadingLevel = 1 | 2 | 3 | 4 | 5 | 6

export type InlineNode =
  | { type: 'text'; text: string }
  | { type: 'code'; text: string }
  | { type: 'strong' | 'emphasis'; children: InlineNode[] }

export interface SectionNode {
  type: 'section'
  heading: { level: HeadingLevel; title: string }
  children: BlockNode[]
}

export interface ListItemNode {
  type: 'list_item'
  children: BlockNode[]
}

export interface TableCellNode {
  type: 'table_cell'
  header: boolean
  children: InlineNode[]
}

export interface TableRowNode {
  type: 'table_row'
  children: TableCellNode[]
}

export type BlockNode =
  | SectionNode
  | { type: 'paragraph'; children: InlineNode[] }
  | { type: 'list'; ordered: boolean; children: ListItemNode[] }
  | { type: 'quote'; children: BlockNode[] }
  | { type: 'table'; caption?: string; children: TableRowNode[] }

// This is the decoded document model. It contains no HTML, Markdown, or UI state.
export interface DocumentBody {
  schema_version: 1
  'doc-root': SectionNode
}
