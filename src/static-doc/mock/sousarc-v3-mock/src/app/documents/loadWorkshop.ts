import type { BookDocument, BookTag, PageDocument, WorkshopDocuments, WorkshopInfo } from './types.ts'
import { DocumentSourceError, fetchJson, readArray, readObject, readString, readText } from './json.ts'
import { documentKey, tagKey } from './targets.ts'

function parseWorkshop(value: unknown, location: string): WorkshopInfo {
  const info = readObject(value, location)
  return {
    workshop_id: readString(info.workshop_id, `${location}: workshop_id`),
    workshop_title: readString(info.workshop_title, `${location}: workshop_title`),
    books: readArray(info.books, `${location}: books`).map((book, index) =>
      readString(book, `${location}: books[${index}]`),
    ),
  }
}

function parsePage(value: unknown, location: string): PageDocument {
  const page = readObject(value, location)
  return {
    page_title: readString(page.page_title, `${location}: page_title`),
    page_id: readString(page.page_id, `${location}: page_id`),
    page_uuid: readString(page.page_uuid, `${location}: page_uuid`),
    ...(page.summary === undefined ? {} : { summary: readText(page.summary, `${location}: summary`) }),
    ...(page.body_path === undefined ? {} : { body_path: readString(page.body_path, `${location}: body_path`) }),
    child_pages: readArray(page.child_pages, `${location}: child_pages`).map((child, index) =>
      parsePage(child, `${location}.child_pages[${index}]`),
    ),
  }
}

function parseTag(value: unknown, location: string): BookTag {
  const tag = readObject(value, location)
  return {
    tag_title: readString(tag.tag_title, `${location}: tag_title`),
    tag_id: readString(tag.tag_id, `${location}: tag_id`),
    ...(tag.summary === undefined ? {} : { summary: readText(tag.summary, `${location}: summary`) }),
  }
}

function parseBook(value: unknown, location: string): BookDocument {
  const book = readObject(value, location)
  return {
    book_title: readString(book.book_title, `${location}: book_title`),
    book_id: readString(book.book_id, `${location}: book_id`),
    book_uuid: readString(book.book_uuid, `${location}: book_uuid`),
    ...(book.summary === undefined ? {} : { summary: readText(book.summary, `${location}: summary`) }),
    ...(book.body_path === undefined ? {} : { body_path: readString(book.body_path, `${location}: body_path`) }),
    child_pages: readArray(book.child_pages, `${location}: child_pages`).map((page, index) =>
      parsePage(page, `${location}.child_pages[${index}]`),
    ),
    'book-tags': readArray(book['book-tags'], `${location}: book-tags`).map((tag, index) =>
      parseTag(tag, `${location}.book-tags[${index}]`),
    ),
  }
}

// Asset keys are paths relative to the workshop folder, independent of document IDs.
export async function loadWorkshop(
  assetUrls: Record<string, string>,
  signal?: AbortSignal,
): Promise<WorkshopDocuments> {
  const path = 'workshop-info.json'
  const workshop = parseWorkshop(await fetchJson(assetUrls, path, path, signal), path)
  const books = await Promise.all(workshop.books.map(async (bookPath, index) => {
    const location = `books[${index}]`
    return parseBook(await fetchJson(assetUrls, bookPath, location, signal), location)
  }))

  // Validate the complete hierarchy before any collapsed tree or editor uses it.
  // Compare generated keys too: arbitrary identifiers can collide across kinds.
  const locations = new Map<string, string>()
  function register(key: string, location: string) {
    const previous = locations.get(key)
    if (previous !== undefined) {
      throw new DocumentSourceError(`生成キーが重複しています。「${location}」と「${previous}」を確認してください。`)
    }
    locations.set(key, location)
  }
  function visitPage(page: PageDocument, location: string) {
    register(documentKey('page', page.page_uuid), `${location}: page_uuid`)
    page.child_pages.forEach((child, index) => visitPage(child, `${location}.child_pages[${index}]`))
  }
  books.forEach((book, index) => {
    const location = `books[${index}]`
    register(documentKey('book', book.book_uuid), `${location}: book_uuid`)
    book.child_pages.forEach((page, index) => visitPage(page, `${location}.child_pages[${index}]`))
    book['book-tags'].forEach((tag, index) =>
      register(tagKey(book.book_uuid, tag.tag_id), `${location}.book-tags[${index}]: tag_id`),
    )
  })
  return { workshop, books }
}
