import init, { decode as decodeMessage, encode_write } from './generated/sousarc_ssdf.js'

let loading: ReturnType<typeof init> | undefined
function load() {
  loading ??= init().catch((error) => {
    loading = undefined
    throw error
  })
  return loading
}

export async function decode(kind: string, bytes: Uint8Array) {
  await load()
  return decodeMessage(kind, bytes)
}

export async function encodeWrite(kind: 'create' | 'update' | 'reorder' | 'movePage' | 'library', value: unknown): Promise<Uint8Array> {
  await load()
  return encode_write(kind, value)
}
