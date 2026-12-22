import type { BlockNode, EditableBody, HeadingLevel, InlineNode } from '../reader/types.ts'

/** Persist only the authored selection. Document and export ids are never credentials. */
export interface Endpoint { key: string; offset: number }
export interface OwnerCell { key: string; row: number; col: number; rowspan: number; colspan: number }
export type RowTarget = { kind: 'row'; table: string; keys: string[] }
export type RectTarget = { kind: 'rect'; table: string; width: number; height: number; owners: OwnerCell[] }
export type CellTarget = { kind: 'cell'; table: string; key: string }
export type RangeTarget = { kind: 'range'; parent: string; start: Endpoint; end: Endpoint }
export type ReferenceTarget =
  | RowTarget | RectTarget | CellTarget | RangeTarget
  | { kind: 'heading' | 'section' | 'table'; key: string }
  | { kind: 'blocks'; parent: string; keys: string[] }

/** Only the author can publish one result. A reader uses the export ID. */
export type ResultTarget = { kind: 'result'; region: string; output: string }
export type ExportTarget = ReferenceTarget | ResultTarget

export interface DocumentExport {
  id: string
  name: string
  target: ExportTarget
}

export type SnippetReference = {
  kind: 'snippet'
  document: string
  target?: { kind: 'heading' | 'table'; key: string } | RowTarget
  mode?: 'full' | 'headings' | 'sections'
  query?: string
  depth?: number
  lines?: number
  chars?: number
  keep_breaks?: boolean
  small_heading?: boolean
}

export type Reference =
  | { kind: 'import'; document: string; export_id: string }
  | { kind: 'retrieve'; document: string; target: ReferenceTarget; basis?: string }
  | { kind: 'index'; document?: string; open?: number }
  | SnippetReference

export interface InlineReferenceNode {
  type: 'inline_reference'
  key: string
  ref: Extract<Reference, { kind: 'import' | 'retrieve' }>
}
export type AnyReferenceNode = InlineReferenceNode | ReferenceNode

export interface ReferenceNode {
  type: 'block_reference'
  key: string
  ref: Reference
}

/** Denials have only a key. Budget failures have a key and limited, never content. */
export type ReferenceSource =
  | { key: string; version: string; title: string; body: EditableBody | null; limited?: never }
  | { key: string; version?: never; title?: never; body?: never; limited?: true }

export type ReferenceIssue = 'unavailable' | 'missing_export' | 'missing_target' | 'cycle' | 'limit' | 'empty' | 'formula' | 'incompatible' | 'reselect'

export interface ReferenceResult {
  blocks: BlockNode<true>[]
  inlines?: InlineNode<true>[]
  /** Re-evaluate on draft edits only when this result reads the root, even indirectly. */
  usesRoot?: boolean
  issue?: ReferenceIssue
  document?: string
  anchor?: string
  title?: string
  headings?: { anchor: string; level: HeadingLevel; depth: number; title: string }[]
}

export interface ReferenceStep {
  evaluation?: import('../functions/values.ts').Evaluation
  needed: string[]
  results: Record<string, ReferenceResult>
}
