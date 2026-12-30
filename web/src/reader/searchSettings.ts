import type { Entry, Hit } from './types.ts'
import type { RelationWeights, SearchCapabilities, SearchInput } from './searchTypes.ts'
import { parseSearchExpression, SearchInputError } from './searchExpression.ts'

export const methodNames = {
  exact: '完全一致', prefix: '前方一致', partial: '部分一致', regex: '正規表現', distance: '編集距離',
  bm25: 'BM25', vector: 'ベクトル',
}
export const fieldNames = {
  title: 'タイトル', id: 'ID', summary: '要約', overview: '概要', heading: '見出し', body: '本文', table: '表',
} satisfies Record<Hit['field'], string>
export const kindNames = { book: 'Book', page: 'Page', tag: 'Tag' } satisfies Record<Entry['kind'], string>
export const preprocessNames: Record<string, string> = {
  whitespace: '空白で分割', lines: '行で分割', identity: '正規化のみ', raw: '原文のまま', lindera: '形態素解析（Lindera）',
}

export const relationDefaults = { parent: 10, child: 5, tag: 3, link: 1 }
export const relationNames = { parent: '親へ', child: '子へ', tag: '付与タグ', link: '内部リンク' }

export interface SearchSettings {
  resolution?: SearchInput['resolution']
  boolean: boolean
  methods: Record<string, number>
  fields: Hit['field'][]
  kinds: Entry['kind'][]
  preprocess: string
  sort: 'tree' | 'relevance'
  explain: boolean
}

export interface Search {
  query: string
  workshop: string | null
  book?: string | null
  // Earlier saved tabs have no settings and replay the original MessagePack search.
  settings?: SearchSettings
  context?: SearchInput['context']
}
export interface SearchDraft {
  query: string
  scope: 'all' | 'workshop' | 'book'
  anchor?: { workshop: string; page: string }
  weights?: RelationWeights
  settings: SearchSettings
}

export function initialDraft(search: Search | null, hasWorkshop: boolean): SearchDraft {
  return {
    query: search?.query ?? '',
    weights: search?.context?.weights,
    scope: search?.book ? 'book' : (search ? search.workshop === null : !hasWorkshop) ? 'all' : 'workshop',
    settings: search?.settings ?? {
      boolean: false, methods: { exact: 1, prefix: 0.5, partial: 0.25 }, fields: Object.keys(fieldNames) as Hit['field'][],
      kinds: ['book', 'page', 'tag'], preprocess: 'whitespace', sort: 'relevance', explain: false,
    },
  }
}

export function scopedCapabilities(available: SearchCapabilities, global: boolean): SearchCapabilities {
  return {
    ...available,
    methods: available.methods.filter(name => Object.hasOwn(methodNames, name) && (!global || ['exact', 'prefix', 'partial'].includes(name))),
    preprocess: available.preprocess.filter(name => Object.hasOwn(preprocessNames, name)
      && (name !== 'lindera' || !!available.dictionary) && (!global || name === 'whitespace')),
  }
}

export function scopedSettings(settings: SearchSettings, available: SearchCapabilities): SearchSettings {
  return {
    ...settings, methods: Object.fromEntries(Object.entries(settings.methods).filter(([key]) => available.methods.includes(key))),
    preprocess: available.preprocess.includes(settings.preprocess) ? settings.preprocess : available.preprocess[0] ?? '',
  }
}

export function searchProblem(error: unknown) {
  return error instanceof SearchInputError ? error.message : '検索条件を確認して再試行してください。'
}

export function searchInput(search: Search & { settings: SearchSettings }): SearchInput {
  const { methods, kinds, fields, preprocess, sort, explain, boolean } = search.settings
  if (!search.query.trim()) throw new SearchInputError('検索語を入力してください。')
  if (search.context?.weights && !Object.values(search.context.weights).every(weight => Number.isInteger(weight) && weight >= 0 && weight <= 10)) {
    throw new SearchInputError('関係の重みは0から10までの整数で指定してください。')
  }
  const weights = Object.values(methods)
  if (!weights.every(weight => Number.isFinite(weight) && weight >= 0 && weight <= 100)) throw new SearchInputError('方式の重みは0から100までの数値で指定してください。')
  if (!weights.some(weight => weight > 0)) throw new SearchInputError('検索方式を選び、重みを0より大きくしてください。')
  if (!kinds.length || !fields.length) throw new SearchInputError('文書の種類と検索フィールドをそれぞれ選んでください。')
  if (!preprocess) throw new SearchInputError('利用できる前処理がありません。')
  return {
    ...(boolean ? { condition: parseSearchExpression(search.query) } : { query: search.query.trim() }),
    ...(search.workshop && { workshop: search.workshop }), ...(search.book && { book: search.book }),
    ...(search.settings.resolution === 'resolved' && { resolution: 'resolved' }),
    methods, kinds, fields, preprocess, sort, explain, context: search.context,
  }
}

function record(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === 'object' && !Array.isArray(value)
}

function knownValues(value: unknown, names: object) {
  return Array.isArray(value) && value.every(name => typeof name === 'string' && Object.hasOwn(names, name))
}

function validWeights(value: unknown): value is RelationWeights | undefined {
  return value === undefined || (record(value) && Object.entries(value).every(([key, n]) =>
    Object.hasOwn(relationDefaults, key) && typeof n === 'number' && Number.isFinite(n)))
}

function validSettings(value: unknown): value is SearchSettings {
  return record(value) && typeof value.boolean === 'boolean' && typeof value.explain === 'boolean'
    && (value.resolution === undefined || value.resolution === 'source' || value.resolution === 'resolved')
    && (value.sort === 'tree' || value.sort === 'relevance') && typeof value.preprocess === 'string'
    && Object.hasOwn(preprocessNames, value.preprocess) && record(value.methods)
    && Object.entries(value.methods).every(([name, weight]) => Object.hasOwn(methodNames, name)
      && typeof weight === 'number' && Number.isFinite(weight))
    && knownValues(value.fields, fieldNames) && knownValues(value.kinds, kindNames)
}

export function validDraft(value: unknown): value is SearchDraft {
  return record(value) && typeof value.query === 'string' && (value.scope === 'all' || value.scope === 'workshop' || value.scope === 'book')
    && (value.anchor === undefined || (record(value.anchor) && typeof value.anchor.workshop === 'string' && typeof value.anchor.page === 'string'))
    && validWeights(value.weights) && validSettings(value.settings)
}

function validContext(value: unknown): value is SearchInput['context'] {
  return value === undefined || (record(value) && validWeights(value.weights)
    && (value.anchor_page == null || typeof value.anchor_page === 'string')
    && (value.active_documents === undefined || (Array.isArray(value.active_documents)
      && value.active_documents.every(key => typeof key === 'string'))))
}

export function validSearch(value: unknown): value is Search {
  if (!record(value) || typeof value.query !== 'string' || (value.workshop !== null && typeof value.workshop !== 'string')) return false
  if (value.settings === undefined) return value.book === undefined
  if (!validSettings(value.settings) || (value.book != null && typeof value.book !== 'string')) return false
  if (!validContext(value.context)) return false
  try {
    searchInput({ query: value.query, workshop: value.workshop, book: value.book, settings: value.settings, context: value.context })
    return true
  } catch { return false }
}
