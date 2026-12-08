import type { DescriptionInput } from '../descriptions.ts'
import type { SaveReceipt } from '../reader/types.ts'
import type { DraftStore } from './draftStore.ts'
import type { EditorApi, EditorWrite } from './editorApi.ts'
import { createPageCommand, editorApi, newBody } from './session.ts'

export interface PageCreation {
  version: 1
  command: Extract<EditorWrite, { mode: 'create' }>
  receipt?: SaveReceipt
}

function creationKey(parent: string) {
  return 'page-creation:' + parent
}

export function preparePageCreation(parent: string, metadata: { title: string; id: string } & DescriptionInput): PageCreation {
  return { version: 1, command: createPageCommand(parent, metadata.title, metadata.id, newBody(), metadata) }
}

export async function readPageCreation(store: DraftStore, parent: string) {
  const stored = await store.read<PageCreation>(creationKey(parent))
  return stored?.version === 1 && stored.command?.mode === 'create' && stored.command.payload?.parent_key === parent
    ? stored : null
}

export class PageCreationStorageError extends Error {}

export async function submitPageCreation(store: DraftStore, creation: PageCreation, signal: AbortSignal,
  api: Pick<EditorApi, 'write'> = editorApi): Promise<SaveReceipt> {
  signal.throwIfAborted()
  if (creation.receipt) return creation.receipt
  const key = creationKey(creation.command.payload.parent_key)
  try {
    await store.write(key, key, creation)
  } catch {
    throw new PageCreationStorageError('作成要求をこの端末に保存できません。再試行してください。')
  }
  signal.throwIfAborted()
  const receipt = await api.write(creation.command, signal)
  signal.throwIfAborted()
  creation.receipt = receipt
  try {
    await store.write(key, key, creation)
  } catch {
    // The original request is still durable and can also recover this receipt.
  }
  signal.throwIfAborted()
  return receipt
}

export function forgetPageCreation(store: DraftStore, parent: string) {
  return store.remove(creationKey(parent))
}
