import { ReaderHttpError } from '../reader/http.ts'
import type { DocumentBody, EditableBody } from '../reader/types.ts'
import { createCalculationSession, createReferenceSession } from '../wasm.ts'
import { ReferenceSources, resolveOutline, type SourceUsage } from './sources.ts'
import type { AnyReferenceNode, ReferenceStep } from './types.ts'

type Root = { documentKey: string; body: EditableBody }
export type Calculation = { key?: string; source?: string; draft?: DocumentBody<boolean> }
export type ReferenceRequest = {
  publicPath: string
  id: number; root?: Root; refs: AnyReferenceNode[]; outline: boolean; calculation?: Calculation; usage?: SourceUsage
}
type Reply =
  | (Pick<ReferenceStep, 'results' | 'evaluation'> & { versions: Record<string, string>; dependencies: Record<string, string[]> })
  | { usage: SourceUsage }
  | { denied: string[] }
  | { status: number }
export type ReferenceReply = Reply & { id: number }

// The client serializes sessions on each worker. Only the external worker
// instantiates a source cache, shared by display, calculation and trial.
let root: Root
let sources: ReferenceSources | undefined
let id: number
function send(reply: Reply) {
  self.postMessage({ id, ...reply } satisfies ReferenceReply)
}

self.onmessage = async ({ data }: MessageEvent<ReferenceRequest>) => {
  id = data.id
  try {
    if (data.root) root = data.root
    const { calculation, refs } = data
    const session = calculation
      ? await createCalculationSession(root.documentKey, calculation.draft ?? root.body, calculation.key, calculation.source)
      : await createReferenceSession(root.documentKey, root.body, refs)
    if (data.outline) {
      const { results } = resolveOutline(session)
      return send({ results, versions: {}, dependencies: Object.fromEntries(refs.map(ref => [ref.key, []])) })
    }
    sources ??= new ReferenceSources(denied => send({ denied }), data.usage, usage => send({ usage }), data.publicPath)
    const versions: Record<string, string> = {}
    const { results, evaluation } = await sources.resolve(session, AbortSignal.timeout(30_000), versions)
    send({ results, evaluation, versions, dependencies: sources.dependencies(refs, versions, root) })
  } catch (error) {
    send({ status: error instanceof ReaderHttpError ? error.status : error instanceof RangeError ? 413 : 0 })
  }
}
