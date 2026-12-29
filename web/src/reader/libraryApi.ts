import { apiPath } from '../publicPath.ts'
import { ReaderHttpError } from './api.ts'
import type { DescriptionInput } from '../descriptions.ts'
import type { Entry, Workshop } from './types.ts'

export type TransferTarget = {
  mode: 'copy' | 'cut'
  source_key: string
  workshop_key: string
  target_key: string | null
}

export type LibraryCommand =
  | { action: 'create_workshop'; request_id: string; title: string; id: string }
  | ({ action: 'create_book'; request_id: string; workshop_key: string; title: string; id: string | null } & Partial<DescriptionInput>)
  | ({ action: 'create_tag'; request_id: string; workshop_key: string; book_key: string | null; title: string; id: string | null } & Partial<DescriptionInput>)
  | { action: 'check_paste'; target: TransferTarget }
  | { action: 'paste'; request_id: string; target: TransferTarget; revision: string }
  | { action: 'check_delete'; key: string }
  | { action: 'delete' | 'restore'; request_id: string; key: string; revision: string }
  | { action: 'list_deleted'; workshop_key: string }

export type LibraryResult = {
  entry: Entry | null
  workshop: Workshop | null
  revision: string
  count: number
  deleted: { entry: Entry; count: number }[]
}

export async function libraryCommand(command: LibraryCommand, signal?: AbortSignal): Promise<LibraryResult> {
  const { encodeWrite, decode } = await import('../wasm.ts')
  const body = new Uint8Array(await encodeWrite('library', command))
  const response = await fetch(apiPath('/library/command'), {
    method: 'POST', credentials: 'same-origin', cache: 'no-store', signal, body,
    headers: { Accept: 'application/msgpack', 'Content-Type': 'application/msgpack', 'X-SousARC-CSRF': '1' },
  })
  if (response.status === 401) window.dispatchEvent(new Event('sousarc-session-expired'))
  if (response.status !== 200) throw new ReaderHttpError(response.status)
  if (response.headers.get('content-type')?.split(';', 1)[0].trim() !== 'application/msgpack') throw new Error('Expected MessagePack')
  return await decode('libraryResult', new Uint8Array(await response.arrayBuffer())) as LibraryResult
}
