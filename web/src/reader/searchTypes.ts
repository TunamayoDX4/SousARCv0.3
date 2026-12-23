import type { Entry, Hit } from './types.ts'

export type SearchCondition = { term: string } | { and: SearchCondition[] } | { or: SearchCondition[] } | { not: SearchCondition }

export type RelationWeights = Partial<Record<'parent' | 'child' | 'tag' | 'link', number>>

export interface SearchInput {
  resolution?: 'source' | 'resolved'
  context?: { active_documents?: string[]; anchor_page?: string | null; weights?: RelationWeights }
  query?: string
  condition?: SearchCondition
  workshop?: string | null
  book?: string | null
  preprocess?: string
  methods?: Record<string, number>
  fields?: Hit['field'][]
  kinds?: Entry['kind'][]
  sort?: 'relevance' | 'tree'
  limit?: number
  explain?: boolean
}

export interface SearchEvidence {
  method: string
  term: string
  field: string
  anchor: string | null
  fragment: number
  start: number
  end: number
  raw: number
  normalized: number
  contribution: number
}

export interface SearchHit extends Hit {
  reference_key?: string
  proximity?: {
    anchor_distance: number | null
    active_distance: number | null
    anchor_strength?: number
    active_strength?: number
    bonus: number
  }
  score: number
  evidence?: SearchEvidence[]
}

export interface SearchResult {
  hits: SearchHit[]
  incomplete: boolean
}

export interface SearchCapabilities {
  vector_model?: string
  methods: string[]
  preprocess: string[]
  dictionary: { name: string; fingerprint: string } | null
}
