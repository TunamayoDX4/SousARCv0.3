import { ReaderHttpError } from '../reader/http.ts'
import type { DocumentBody, EditableBody } from '../reader/types.ts'
import { createCalculationSession, createReferenceSession } from '../wasm.ts'
import { ReferenceSources } from './sources.ts'
import type { AnyReferenceNode, ReferenceStep } from './types.ts'

type Root = { documentKey: string; body: EditableBody }
export type Calculation = { key?: string; source?: string; draft?: DocumentBody<boolean> }
export type ReferenceRequest = { root?: Root; refs: AnyReferenceNode[]; calculation?: Calculation }
export type ReferenceReply =
  | (Pick<ReferenceStep, 'results' | 'evaluation'> & { versions: Record<string, string>; dependencies: Record<string, string[]> })
  | { denied: string[] }
  | { status: number }

// A single session owns the browser cache. Draft changes only replace the root.
let root: Root
const sources = new ReferenceSources(denied => self.postMessage({ denied } satisfies ReferenceReply))
self.onmessage = async ({ data }: MessageEvent<ReferenceRequest>) => {
  let reply: ReferenceReply
  try {
    if (data.root) root = data.root
    const { calculation, refs } = data
    const session = calculation
      ? await createCalculationSession(root.documentKey, calculation.draft ?? root.body, calculation.key, calculation.source)
      : await createReferenceSession(root.documentKey, root.body, refs)
    const versions: Record<string, string> = {}
    const { results, evaluation } = await sources.resolve(session, AbortSignal.timeout(30_000), versions)
    reply = { results, evaluation, versions, dependencies: sources.dependencies(refs, versions, root) }
  } catch (error) {
    reply = { status: error instanceof ReaderHttpError ? error.status : error instanceof RangeError ? 413 : 0 }
  }
  self.postMessage(reply)
}
