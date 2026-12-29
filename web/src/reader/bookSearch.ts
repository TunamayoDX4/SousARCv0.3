import { apiPath, publicPath } from '../publicPath.ts'
import { ReaderHttpError } from './api.ts'
import { expectJson, fetchSearch } from './bookSearchHttp.ts'
import type { BookSearchReply, BookSearchRequest } from './bookSearch.worker.ts'
import type { SearchInput, SearchResult } from './searchTypes.ts'

const sessionExpired = 'sousarc-session-expired'
const localTimeout = 30_000
const localRequestLimit = 32 * 1024
const uuid = /^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/i

export class BookSearchClient {
  private worker?: Worker
  private active?: AbortController
  private scope?: string
  private disposed = false
  private readonly expire = () => this.dispose()

  constructor() {
    globalThis.window?.addEventListener(sessionExpired, this.expire)
  }

  async search(request: SearchInput, signal: AbortSignal): Promise<SearchResult> {
    signal.throwIfAborted()
    if (this.disposed) throw new DOMException('Search client closed', 'AbortError')
    const controller = new AbortController()
    const currentSignal = controller.signal
    const abort = () => controller.abort(signal.reason)
    this.active?.abort()
    this.active = controller
    const { book, workshop } = request
    const scope = JSON.stringify([workshop ?? null, book ?? null])
    if (this.scope !== scope) {
      this.stopWorker()
      this.scope = scope
    }

    try {
      signal.addEventListener('abort', abort, { once: true })
      signal.throwIfAborted()
      const methods = request.methods instanceof Map ? Object.fromEntries(request.methods) : request.methods
      const json = JSON.stringify({ ...request, methods })
      if (request.resolution !== 'resolved' && book && uuid.test(book) && (workshop == null || uuid.test(workshop))
          && json.length <= localRequestLimit
          && new TextEncoder().encode(json).byteLength <= localRequestLimit
          && typeof Worker !== 'undefined' && typeof WebAssembly !== 'undefined') {
        const job: BookSearchRequest = { publicPath, book, workshop: workshop ?? null, json }
        const local = await this.runLocally(job, currentSignal)
        currentSignal.throwIfAborted()
        if (local) return local
      }
      const response = await fetchSearch(apiPath('/search'), { signal: currentSignal, body: json })
      expectJson(response)
      const result: SearchResult = await response.json()
      currentSignal.throwIfAborted()
      return result
    } catch (error) {
      if (error instanceof ReaderHttpError) {
        if (error.status === 401) {
          this.dispose()
          globalThis.window?.dispatchEvent(new Event(sessionExpired))
        } else if (error.status === 403 || error.status === 404) {
          this.stopWorker()
        }
      }
      throw error
    } finally {
      signal.removeEventListener('abort', abort)
      if (this.active === controller) this.active = undefined
    }
  }

  dispose() {
    this.disposed = true
    globalThis.window?.removeEventListener(sessionExpired, this.expire)
    this.active?.abort()
    this.active = undefined
    this.scope = undefined
    this.stopWorker()
  }

  private stopWorker() {
    this.worker?.terminate()
    this.worker = undefined
  }

  private runLocally(job: BookSearchRequest, signal: AbortSignal): Promise<SearchResult | undefined> {
    signal.throwIfAborted()
    let worker: Worker
    try {
      this.worker ??= new Worker(new URL('./bookSearch.worker.ts', import.meta.url), { type: 'module' })
      worker = this.worker
    } catch {
      return Promise.resolve(undefined)
    }
    return new Promise((resolve, reject) => {
      const disposeListeners = () => {
        clearTimeout(timer)
        signal.removeEventListener('abort', abort)
        worker.onmessage = worker.onerror = worker.onmessageerror = null
      }
      const fallback = () => {
        disposeListeners()
        this.stopWorker()
        resolve(undefined)
      }
      const abort = () => {
        disposeListeners()
        this.stopWorker()
        reject(signal.reason)
      }
      const timer = setTimeout(fallback, localTimeout)
      signal.addEventListener('abort', abort, { once: true })
      worker.onerror = event => {
        event.preventDefault()
        fallback()
      }
      worker.onmessageerror = fallback
      worker.onmessage = ({ data }: MessageEvent<BookSearchReply>) => {
        if ('result' in data) {
          disposeListeners()
          resolve(data.result)
        } else if ('status' in data) {
          disposeListeners()
          this.stopWorker()
          reject(new ReaderHttpError(data.status))
        } else {
          fallback()
        }
      }
      try {
        worker.postMessage(job)
      } catch {
        fallback()
      }
    })
  }
}
