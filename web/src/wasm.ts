import init, { decode as decodeMessage } from './generated/sousarc_ssdf.js'

let loading: ReturnType<typeof init> | undefined
export async function decode(kind: string, bytes: Uint8Array) {
  loading ??= init().catch((error) => {
    loading = undefined
    throw error
  })
  await loading
  return decodeMessage(kind, bytes)
}
