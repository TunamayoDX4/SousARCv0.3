import type { OpenDocumentLink } from './documentLink.ts'
import type { Entry, ReorderEntries } from './types.ts'

export type CollectionLayout = 'list' | 'small' | 'large'
export type CollectionSort = 'manual' | 'name-asc' | 'name-desc'

export interface CollectionItem {
  entry: Entry
  path: string
  tags: Entry[]
  short_summary?: string | null
  overview_markdown?: string | null
  snippet?: string | null
}

export interface CollectionResponse {
  items: CollectionItem[]
  order_revision?: string | null
  tag_order_revision?: string | null
}

export type CollectionField = 'kind' | 'title' | 'id' | 'path' | 'summary' | 'tags' | 'overview' | 'snippet'
export interface CollectionDefinition {
  fields: readonly CollectionField[]
  actions: readonly ('open' | 'open-body' | 'reorder')[]
}

export interface DocumentCollectionProps {
  collection: CollectionResponse
  layout: CollectionLayout
  sort: CollectionSort
  label: string
  definition?: CollectionDefinition
  onOpen: (entry: Entry) => void
  onDocumentLink: OpenDocumentLink
  onReorder?: (input: ReorderEntries) => Promise<void>
}
