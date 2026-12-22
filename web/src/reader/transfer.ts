import type { EditorState } from '../editor/session.ts'
import type { Entry, Tree } from './types.ts'
import type { Decision, Preview, PreviewItem } from './transferApi.ts'
import { owningBook } from './documentMenu.ts'
import { groupEntries } from './tree.ts'

export const extensions = { book: '.sarcbook', page: '.sarcpage', tag: '.sarctag' }
export const kinds = { book: 'Book', page: 'Page', tag: 'Tag' }
export const actions = {
  add: '新規追加', merge: 'マージ', keep: '既存を保持', replace: 'アップロード側を採用', copy: '別名で追加', conflict: '要確認',
}

export function destinationProblem(root: Entry, target: Entry | null) {
  if (root.kind === 'book' && target) return 'Book は WorkShop のメニューから追加してください。'
  if (root.kind === 'page' && (!target || target.kind === 'tag')) return 'Page は Book または Page のメニューから追加してください。'
  if (root.kind === 'tag' && target && target.kind !== 'book') return 'Tag は WorkShop または Book のメニューから追加してください。'
  return ''
}

export function candidateKey(item: PreviewItem, decision?: Decision) {
  return decision?.target ?? (item.candidates.length === 1 ? item.candidates[0].key : undefined)
}

export function unresolved(item: PreviewItem, decision?: Decision) {
  if (item.action === 'conflict') return true
  if (item.action === 'merge') return item.conflicts.some(block => !decision?.choices?.[block.key])
  return false
}

export function affectedDocuments(preview: Preview, decisions: ReadonlyMap<string, Decision>) {
  const keys = new Set<string>()
  for (const item of preview.items) {
    if (item.action === 'add' || item.action === 'copy') continue
    keys.add(item.entry.key)
    const candidate = candidateKey(item, decisions.get(item.source))
    if (candidate) keys.add(candidate)
  }
  return keys
}

export function downloadDocuments(root: Entry, tree: Tree | undefined, include: boolean) {
  const keys = new Set([root.key])
  if (tree && root.kind !== 'tag') {
    const groups = groupEntries(tree.entries)
    for (const key of keys) {
      for (const child of groups.get(key) ?? []) keys.add(child.key)
    }
    // タグ付与・直接参照はツリーにないため、参照される可能性がある範囲も確認する。
    const book = owningBook(root, tree)?.key
    for (const tag of tree.entries) {
      if ((include && tag.scope === 'workshop') || (tag.scope === 'book' && tag.parent === book)) keys.add(tag.key)
    }
  }
  return keys
}

export function editProblem(state: Pick<EditorState, 'phase' | 'dirty' | 'pending' | 'saving' | 'conflict'>) {
  if (state.saving) return '保存中です。完了までお待ちください。'
  if (state.pending) return '保存結果が未確認です。編集タブで保存を再試行してください。'
  if (state.conflict) return '保存内容が競合しています。編集タブで競合を解決してください。'
  if (state.dirty) return '未保存の変更があります。編集タブで内容を確認して保存してください。'
  if (state.phase !== 'ready') return '編集状態を確認できません。編集タブの読み込みを確認してください。'
  return ''
}
