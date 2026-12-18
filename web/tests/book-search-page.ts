import { BookSearchClient } from '../src/reader/bookSearch.ts'
import type { SearchInput } from '../src/reader/searchTypes.ts'

let client = new BookSearchClient()
const controls = {
  async searchBook(request: SearchInput, methods?: [string, number][]) {
    try {
      // A caller can supply a Map internally, but both search transports must send an object.
      if (methods) request = { ...request, methods: new Map(methods) as unknown as SearchInput['methods'] }
      return await client.search(request, new AbortController().signal)
    } catch (error) {
      return { name: error instanceof Error ? error.name : 'Error', status: (error as { status?: number }).status }
    }
  },
  resetBookSearch() {
    client.dispose()
    client = new BookSearchClient()
  },
}

type BookSearchControls = typeof controls
declare global {
  interface Window extends BookSearchControls {}
}

Object.assign(window, controls)
