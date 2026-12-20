import { evaluateFunctions } from '../wasm.ts'
import type { DocumentBody } from '../reader/types.ts'
import type { Evaluation } from './values.ts'

export type CalculationRequest = {
  id: number; body: DocumentBody<boolean>; key?: string; source?: string
}
export type CalculationReply = Evaluation & { id: number }

self.onmessage = async ({ data: { id, body, key, source } }: MessageEvent<CalculationRequest>) => {
  let reply: CalculationReply
  try {
    reply = { id, results: await evaluateFunctions(body, key, source) }
  } catch {
    reply = { id, failed: true }
  }
  self.postMessage(reply)
}
