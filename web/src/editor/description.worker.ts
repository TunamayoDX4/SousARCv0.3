import { measureDescription, type DescriptionKind, type DescriptionMeasurement } from '../wasm.ts'

export interface MeasurementRequest {
  id: number
  kind: DescriptionKind
  source: string
}

export type MeasurementReply = { id: number; value: DescriptionMeasurement } | { id: number; error: true }

self.onmessage = async ({ data: { id, kind, source } }: MessageEvent<MeasurementRequest>) => {
  let reply: MeasurementReply
  try {
    reply = { id, value: await measureDescription(kind, source) }
  } catch {
    reply = { id, error: true }
  }
  self.postMessage(reply)
}
