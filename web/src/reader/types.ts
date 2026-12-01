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

export interface DocumentHeader {
  entry: Entry
  breadcrumbs: { segment: string; entry: Entry | null }[]
  tags: Entry[]
  summary: string | null
}

export interface Tree {
  workshop: Workshop
  entries: Entry[]
}

export interface Hit {
  entry: Entry
  field: 'title' | 'id' | 'heading' | 'body'
  anchor: string | null
  snippet: string
}

type HeadingLevel = 1 | 2 | 3 | 4 | 5 | 6

export type InlineNode =
  | { type: 'text' | 'code'; text: string }
  | { type: 'strong' | 'emphasis'; children: InlineNode[] }

type SectionNode = {
  type: 'section'
  anchor: string
  heading: { level: HeadingLevel; title: string }
  children: BlockNode[]
}

type TableCell = { type: 'table_cell'; header: boolean; children: InlineNode[] }
export type TableRow = { type: 'table_row'; children: TableCell[] }

export type BlockNode =
  | SectionNode
  | { type: 'paragraph'; children: InlineNode[] }
  | { type: 'quote'; children: BlockNode[] }
  | { type: 'list'; ordered: boolean; children: { type: 'list_item'; children: BlockNode[] }[] }
  | { type: 'table'; anchor: string; caption?: string; children: TableRow[] }

export interface DocumentBody {
  schema_version: 1
  'doc-root': SectionNode
}
