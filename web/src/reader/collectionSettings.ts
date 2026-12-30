import { storageName } from '../publicPath.ts'
import type { CollectionLayout, CollectionSort } from './collectionTypes.ts'

export const collectionLayouts = { list: '一覧', small: '小カード', large: '大カード' } satisfies Record<CollectionLayout, string>
export const collectionSorts = { manual: '本棚順', 'name-asc': '名前の昇順', 'name-desc': '名前の降順' } satisfies Record<CollectionSort, string>

export type CollectionDisplay = { layout: CollectionLayout; sort: CollectionSort }
export const defaultCollectionDisplay: CollectionDisplay = { layout: 'list', sort: 'manual' }

export function isCollectionLayout(value: unknown): value is CollectionLayout {
  return typeof value === 'string' && Object.hasOwn(collectionLayouts, value)
}

export function isCollectionSort(value: unknown): value is CollectionSort {
  return typeof value === 'string' && Object.hasOwn(collectionSorts, value)
}

export function validCollectionDisplay(value: unknown): value is CollectionDisplay {
  return !!value && typeof value === 'object' && 'layout' in value && 'sort' in value
    && isCollectionLayout(value.layout) && isCollectionSort(value.sort)
}

export const collectionPreferenceKey = (owner: string) => storageName(`sousarc.reader.collection.v1:${owner}`)

export function readCollectionDisplay(owner: string): CollectionDisplay | undefined {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(collectionPreferenceKey(owner)) ?? 'null')
    if (validCollectionDisplay(saved)) return saved
  } catch { /* 保存領域が使えない場合は既定の表示を使う。 */ }
  return undefined
}

export function saveCollectionDisplay(owner: string, display: CollectionDisplay) {
  try {
    localStorage.setItem(collectionPreferenceKey(owner), JSON.stringify(display))
  } catch { /* 表示設定は開いている画面内でも保持する。 */ }
}
