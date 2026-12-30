import init, { loadDictionaryFromBytes, Tokenizer } from 'lindera-wasm'
import { createWasmLoader } from '../wasmInput.ts'
import { fetchSearch, readLimited } from './bookSearchHttp.ts'
import type { SearchCapabilities } from './searchTypes.ts'

export type SearchDictionary = NonNullable<SearchCapabilities['dictionary']>

interface LinderaToken {
  surface: string
  byteStart: number
  byteEnd: number
  details: string[]
}

const dictionaryFiles = [
  'dict.trie', 'dict.valsidx', 'dict.vals', 'dict.wordsidx',
  'dict.words', 'matrix.mtx', 'char_def.bin', 'unk.bin',
] as const
const dictionaryLimit = 64 * 1024 * 1024
const load = createWasmLoader(init, new URL('../../node_modules/lindera-wasm/lindera_wasm_bg.wasm', import.meta.url))

export async function loadAnalyzer({ name, fingerprint }: SearchDictionary, searchPath: string) {
  await load()
  const path = `${searchPath}/dictionary/${fingerprint}`
  const accept = 'application/octet-stream'
  const metadataBytes = await readLimited(await fetchSearch(`${path}/metadata.json`, { accept }), 32 * 1024)
  const metadata = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(metadataBytes))
  if (metadata.name !== name || metadata.lindera_version !== '7.3.0' || metadata.format_version !== 3
      || !Array.isArray(metadata.dictionary_schema?.fields)) {
    throw new Error('Unsupported search dictionary format')
  }
  // Lindera's token details omit the four common dictionary fields.
  const fields: string[] = metadata.dictionary_schema.fields.slice(4)
  const baseForm = fields.indexOf('base_form')
  const reading = fields.indexOf('reading')
  const pos = fields.indexOf('part_of_speech')
  let remaining = dictionaryLimit - metadataBytes.byteLength
  const components: Uint8Array[] = [metadataBytes]
  for (const file of dictionaryFiles) {
    const bytes = await readLimited(await fetchSearch(`${path}/${file}`, { accept }), remaining)
    if (!bytes.byteLength) throw new Error('Empty search dictionary file')
    components.push(bytes)
    remaining -= bytes.byteLength
  }
  const dictionary = loadDictionaryFromBytes(
    components[0], components[1], components[2], components[3], components[4],
    components[5], components[6], components[7], components[8],
  )
  let tokenizer: Tokenizer
  try {
    tokenizer = new Tokenizer(dictionary)
  } finally {
    dictionary.free()
  }
  return {
    analyze: (text: string) => tokenizer.tokenize(text).map((token: LinderaToken) => ({
      surface: token.surface,
      base_form: detail(token.details[baseForm]),
      reading: detail(token.details[reading]),
      part_of_speech: detail(token.details[pos]),
      start: token.byteStart,
      end: token.byteEnd,
    })),
    free: () => tokenizer.free(),
  }
}

function detail(value: string | undefined): string | null {
  return value && value !== '*' && value !== 'UNK' ? value : null
}
