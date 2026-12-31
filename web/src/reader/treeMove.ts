import { moveTreeEntry, PageIdConflict, ReaderHttpError } from './api.ts'
import type { MovePageConflict, MovePageReceipt, TreeMove } from './types.ts'

type MoveNotice = { workshop: string; source_key: string } & (
  | ({ type: 'id-conflict' } & MovePageConflict)
  | ({ type: 'tags-suspended' } & MovePageReceipt)
)

declare global {
  interface WindowEventMap {
    'sousarc-tree-move-notice': CustomEvent<MoveNotice>
  }
}

function notify(detail: MoveNotice) {
  window.dispatchEvent(new CustomEvent('sousarc-tree-move-notice', { detail }))
}

export async function applyTreeMove(workshop: string, input: TreeMove, refresh: () => Promise<void>) {
  const context = { workshop, source_key: 'entries' in input ? input.entries[0].source_key : input.source_key }
  try {
    const receipt = await moveTreeEntry(workshop, input)
    if (receipt?.suspended_tags.length) {
      notify({ type: 'tags-suspended', ...context, suspended_tags: receipt.suspended_tags })
    }
  } catch (error) {
    if (error instanceof PageIdConflict) notify({ type: 'id-conflict', ...context, conflicts: error.conflicts })
    else if (error instanceof ReaderHttpError && error.status >= 400 && error.status < 500 && error.status !== 408) {
      console.error('tree.move.denied')
    } else {
      console.error('tree.move.unknown')
    }
    // 応答が途切れていても、書き込みが確定している場合がある。
    try { await refresh() } catch {
      console.error('tree.refresh.failure')
    }
    throw error
  }
  try { await refresh() } catch (error) {
    console.error('tree.refresh.failure')
    throw error
  }
}
