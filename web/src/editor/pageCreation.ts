import type { DescriptionInput } from '../descriptions.ts'
import { currentBody, needsSsdfV9Upgrade, upgradeSsdfV9, writableVersion } from '../migration/ssdfV9.ts'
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
  api: Pick<EditorApi, 'write'> & Partial<Pick<EditorApi, 'findReceipt'>> = editorApi): Promise<SaveReceipt> {
  signal.throwIfAborted()
  if (creation.receipt) return creation.receipt
  if (!writableVersion(creation.command.payload.body.schema_version)) {
    try {
      if (!api.findReceipt) throw new Error('Receipt service unavailable')
      const completed = await api.findReceipt(creation.command, signal)
      if (completed) {
        creation.receipt = completed
        return completed
      }
      const payload = creation.command.payload
      const body = currentBody(needsSsdfV9Upgrade(payload.body) ? await upgradeSsdfV9(payload.body) : payload.body)
      signal.throwIfAborted()
      creation.command = { mode: 'create', payload: { ...payload, body, request_id: crypto.randomUUID() } }
    } catch (error) {
      signal.throwIfAborted()
      throw new PageCreationStorageError('以前の作成要求を確認できません。元の要求はこの端末に残っています。', { cause: error })
    }
  }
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
