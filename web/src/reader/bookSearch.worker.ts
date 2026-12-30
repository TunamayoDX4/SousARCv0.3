import '../browserDiagnostics.ts'
import { createWasmLoader } from '../wasmInput.ts'
import init, { BookSearchSnapshot } from '../generated/sousarc_ssdf.js'
import { apiPath } from '../publicPath.ts'
import { ReaderHttpError } from './api.ts'
import { expectJson, fetchSearch, readLimited, readLocalJson } from './bookSearchHttp.ts'
import type { SearchDictionary, loadAnalyzer } from './bookSearchDictionary.ts'
import type { SearchCapabilities, SearchInput, SearchResult } from './searchTypes.ts'

export interface BookSearchRequest {
  publicPath: string
  book: string
  workshop: string | null
  json: string
}

export type BookSearchReply = { result: SearchResult } | { status: number } | { fallback: true }

interface Revision {
  revision: string
}

const snapshotByteLimit = 8 * 1024 * 1024
const load = createWasmLoader(init, new URL('../generated/sousarc_ssdf_bg.wasm', import.meta.url))
const snapshotDocumentLimit = 2_048

type LinderaAnalyzer = Awaited<ReturnType<typeof loadAnalyzer>>
let snapshot: BookSearchSnapshot | undefined
let dictionary: (SearchDictionary & LinderaAnalyzer) | undefined

async function readRevision(path: string) {
  const { revision } = await readLocalJson<Revision>(await fetchSearch(path))
  if (typeof revision !== 'string' || !revision) throw new Error('Missing search revision')
  return revision
}

async function search({ publicPath, book, workshop, json }: BookSearchRequest): Promise<SearchResult> {
  const searchPath = apiPath('/search', publicPath)
  const path = `${searchPath}/books/${encodeURIComponent(book)}`
  // Bracket capabilities, the snapshot and the search with the authority's visible revision.
  const revision = await readRevision(`${path}/revision`)
  const scope = new URLSearchParams({ book })
  if (workshop !== null) scope.set('workshop', workshop)
  const capabilities = await readLocalJson<SearchCapabilities>(await fetchSearch(`${searchPath}/capabilities?${scope}`))
  const request = JSON.parse(json) as SearchInput
  if ((request.preprocess && !capabilities.preprocess.includes(request.preprocess))
      || Object.keys(request.methods ?? {}).some(name => !capabilities.methods.includes(name))) {
    throw new Error('Search options unavailable in the Book scope')
  }
  const selected = request.preprocess === 'lindera' ? capabilities.dictionary : undefined
  if (request.preprocess === 'lindera' && (selected?.name !== 'ipadic' || !/^[a-f0-9]{64}$/.test(selected.fingerprint))) {
    // IPADIC-NEologd 7.3.0 expands to over 700 MiB before the Wasm loader copies it.
    throw new Error('Search dictionary unavailable within browser limits')
  }

  if (snapshot?.revision !== revision) {
    snapshot?.free()
    snapshot = undefined
    const response = await fetchSearch(`${path}/snapshot`)
    expectJson(response)
    const bytes = await readLimited(response, snapshotByteLimit)
    await load()
    snapshot = new BookSearchSnapshot(bytes)
    if (snapshot.revision !== revision || snapshot.document_count > snapshotDocumentLimit) {
      throw new Error('Search snapshot is stale or exceeds local limits')
    }
  }

  let analyze: LinderaAnalyzer['analyze'] | undefined
  if (selected) {
    if (dictionary?.fingerprint !== selected.fingerprint || dictionary.name !== selected.name) {
      dictionary?.free()
      dictionary = undefined
      const { loadAnalyzer } = await import('./bookSearchDictionary.ts')
      try {
        dictionary = { ...selected, ...await loadAnalyzer(selected, searchPath) }
      } catch (error) {
        if (error instanceof ReaderHttpError && (error.status === 404 || error.status === 503)) {
          throw new Error('Selected dictionary download unavailable', { cause: error })
        }
        throw error
      }
    }
    analyze = dictionary.analyze
  }

  const result: SearchResult = snapshot.search(json, analyze)
  if (await readRevision(`${path}/revision`) !== revision) {
    throw new Error('Search revision changed')
  }
  return result
}

self.onmessage = async ({ data }: MessageEvent<BookSearchRequest>) => {
  let reply: BookSearchReply
  try {
    reply = { result: await search(data) }
  } catch (error) {
    if (error instanceof ReaderHttpError && ![405, 413, 415, 501].includes(error.status)) {
      reply = { status: error.status }
    } else {
      reply = { fallback: true }
    }
  }
  try {
    self.postMessage(reply)
  } catch {
    self.postMessage({ fallback: true })
  }
}
