import config from './documentCollection.json' with { type: 'json' }
import type { CollectionDefinition, CollectionField, CollectionLayout } from './collectionTypes.ts'

export const collectionFieldLabels = {
  kind: '種別',
  title: 'タイトル',
  id: 'ID',
  path: '階層',
  summary: '要約',
  tags: '付与タグ',
  overview: '概要',
  snippet: '本文の抜粋',
} satisfies Record<CollectionField, string>

const actions: readonly CollectionDefinition['actions'][number][] = ['open', 'open-body', 'reorder']

function readOptions<T extends string>(value: unknown, options: readonly T[], label: string): T[] {
  if (!Array.isArray(value)) throw new Error(`Expected collection ${label} array`)
  const selected = new Set<T>()
  for (const entry of value) {
    const option = options.find(item => item === entry)
    if (!option || selected.has(option)) throw new Error(`Invalid collection ${label} value: ${String(entry)}`)
    selected.add(option)
  }
  return [...selected]
}

export function readCollectionDefinition(value: unknown): CollectionDefinition {
  if (!value || typeof value !== 'object' || !('fields' in value) || !('actions' in value)) {
    throw new Error('Expected collection fields and actions')
  }
  return {
    fields: readOptions(value.fields, Object.keys(collectionFieldLabels) as CollectionField[], 'fields'),
    actions: readOptions(value.actions, actions, 'actions'),
  }
}

export const defaultCollectionDefinitions: Record<CollectionLayout, CollectionDefinition> = {
  list: readCollectionDefinition(config.list),
  small: readCollectionDefinition(config.small),
  large: readCollectionDefinition(config.large),
}
