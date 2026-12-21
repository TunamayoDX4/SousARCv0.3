import { ReaderHttpError } from '../reader/api.ts'
import type { EditableBody } from '../reader/types.ts'
import { createReferenceSession } from '../wasm.ts'
import { ReferenceSources } from './sources.ts'
import type { ReferenceNode, ReferenceStep } from './types.ts'

type Root = { documentKey: string; body: EditableBody }
export type ReferenceRequest = { root?: Root; refs: ReferenceNode[] }
export type ReferenceReply = { results: ReferenceStep['results'] } | { status: number }

// The provider serializes batches and terminates this worker on any snapshot change.
let root: Root
const sources = new ReferenceSources()
self.onmessage = async ({ data }: MessageEvent<ReferenceRequest>) => {
  let reply: ReferenceReply
  try {
    if (data.root) root = data.root
    const session = await createReferenceSession(root.documentKey, root.body, data.refs)
    reply = { results: await sources.resolve(session, AbortSignal.timeout(30_000)) }
  } catch (error) {
    reply = { status: error instanceof ReaderHttpError ? error.status : error instanceof RangeError ? 413 : 0 }
  }
  self.postMessage(reply)
}
