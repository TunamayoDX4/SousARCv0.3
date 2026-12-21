import type { BlockNode, EditableBody, HeadingLevel } from '../reader/types.ts'

/** Persist only the authored selection. Document and export ids are never credentials. */
export type ReferenceTarget =
  | { kind: 'heading' | 'section' | 'table'; key: string }
  | { kind: 'blocks'; parent: string; keys: string[] }

export interface DocumentExport {
  id: string
  name: string
  target: ReferenceTarget
}

export type SnippetReference = {
  kind: 'snippet'
  document: string
  target?: { kind: 'heading' | 'table'; key: string }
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
  | { kind: 'retrieve'; document: string; target: ReferenceTarget }
  | { kind: 'index'; document?: string; open?: number }
  | SnippetReference

export interface ReferenceNode {
  type: 'block_reference'
  key: string
  ref: Reference
}

/** A failed read has only a key. Only the worker adds limited for an exhausted budget. */
export type ReferenceSource =
  | { key: string; version: string; title: string; body: EditableBody | null; limited?: never }
  | { key: string; version?: never; title?: never; body?: never; limited?: true }

export type ReferenceIssue = 'unavailable' | 'missing_export' | 'missing_target' | 'cycle' | 'limit' | 'empty' | 'formula'

export interface ReferenceResult {
  blocks: BlockNode<true>[]
  /** Re-evaluate on draft edits only when this result reads the root, even indirectly. */
  usesRoot?: boolean
  issue?: ReferenceIssue
  document?: string
  anchor?: string
  title?: string
  headings?: { anchor: string; level: HeadingLevel; depth: number; title: string }[]
}

export interface ReferenceStep {
  needed: string[]
  results: Record<string, ReferenceResult>
}
