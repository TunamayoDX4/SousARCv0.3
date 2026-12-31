import { apiPath } from '../publicPath.ts'
import { createReaderApi, readerRoutes, ReaderHttpError } from '../reader/api.ts'
import { DescriptionInputError, type DescriptionInput } from '../descriptions.ts'
import type { EditableBody, EditSnapshot, SaveReceipt } from '../reader/types.ts'

export type EditorWrite =
  | { mode: 'create'; payload: Partial<DescriptionInput> & {
    parent_key: string; request_id: string; id: string | null; title: string; body: EditableBody
  } }
  | { mode: 'update'; key: string; payload: Partial<DescriptionInput> & {
    request_id: string; base_revision: string; title?: string; body?: EditableBody; tag_changes?: Record<string, boolean>
  } }

type Decode = (kind: string, bytes: Uint8Array) => Promise<unknown>
type Encode = (kind: 'create' | 'update', value: unknown) => Promise<Uint8Array>

/** WASM validation happens before sending the request. */
export class EditorInputError extends Error {}

function editPath(key: string) {
  return '/documents/' + encodeURIComponent(key) + '/edit'
}

export function createEditorApi(decode: Decode, encode: Encode, fetcher = fetch) {
  const read = createReaderApi(decode, fetcher)

  async function request(path: string, kind: 'editSnapshot' | 'saveReceipt', signal: AbortSignal, bytes?: Uint8Array) {
    signal.throwIfAborted()
    const headers = new Headers({ Accept: 'application/msgpack' })
    if (bytes) {
      headers.set('Content-Type', 'application/msgpack')
      headers.set('X-SousARC-CSRF', '1')
    }
    const response = await fetcher(apiPath(path), {
      method: bytes ? 'POST' : 'GET',
      headers,
      body: bytes && new Uint8Array(bytes),
      signal,
      credentials: 'same-origin',
      cache: 'no-store',
    })
    signal.throwIfAborted()
    if (response.status === 401 && typeof window !== 'undefined') {
      window.dispatchEvent(new Event('sousarc-session-expired'))
    }
    if (response.status === 204 && !bytes && kind === 'saveReceipt') return null
    if (!response.ok) throw new ReaderHttpError(response.status)
    if (response.headers.get('Content-Type')?.split(';', 1)[0].trim() !== 'application/msgpack') {
      throw new Error('Expected MessagePack')
    }
    const buffer = new Uint8Array(await response.arrayBuffer())
    signal.throwIfAborted()
    const dto = await decode(kind, buffer)
    signal.throwIfAborted()
    return dto
  }

  return {
    async parent(key: string, signal: AbortSignal) {
      const header = await read('documentHeader', readerRoutes.documentHeader(key), signal)
      if (header.entry.key !== key || !header.can_create_child_page) throw new ReaderHttpError(403)
      return header.entry
    },
    async load(key: string, signal: AbortSignal) {
      const snapshot = await request(editPath(key) + '?include_tags=true', 'editSnapshot', signal) as EditSnapshot
      if (snapshot.entry.key !== key) throw new Error('Unexpected document')
      return snapshot
    },
    async findReceipt(command: EditorWrite, signal: AbortSignal): Promise<SaveReceipt | null> {
      const key = command.mode === 'create' ? command.payload.parent_key : command.key
      const params = new URLSearchParams({ mode: command.mode, request_id: command.payload.request_id })
      const result = await request(editPath(key) + '-receipt?' + params, 'saveReceipt', signal)
      if (result === null) return null
      return checkedReceipt(command, result as SaveReceipt)
    },
    async write(command: EditorWrite, signal: AbortSignal) {
      signal.throwIfAborted()
      let bytes: Uint8Array
      try {
        bytes = await encode(command.mode, command.payload)
      } catch (error) {
        throw new EditorInputError(error instanceof DescriptionInputError ? error.message : 'タイトル、本文、文書情報を確認して再試行してください。')
      }
      const path = command.mode === 'create' ? '/pages' : editPath(command.key)
      const receipt = await request(path, 'saveReceipt', signal, bytes) as SaveReceipt
      return checkedReceipt(command, receipt)
    },
  }
}

function checkedReceipt(command: EditorWrite, receipt: SaveReceipt): SaveReceipt {
  if (command.mode === 'create'
    ? receipt.entry.kind !== 'page' || receipt.entry.parent !== command.payload.parent_key
    : receipt.entry.key !== command.key) throw new Error('Unexpected save receipt')
  return receipt
}

export type EditorApi = ReturnType<typeof createEditorApi>
