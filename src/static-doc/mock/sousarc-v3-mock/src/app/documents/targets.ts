import type { BookDocument, DocumentTarget, PageDocument } from './types.ts'

export function documentKey(kind: 'book' | 'page', uuid: string): string {
  return `${kind}:${uuid}`
}

export function tagKey(bookUuid: string, tagId: string): string {
  return `${bookUuid}:tag:${tagId}`
}

// Selection and editor identity do not depend on visible rows or table spans.
export function createDocumentIndex(books: BookDocument[]) {
  const targets: DocumentTarget[] = []
  function appendPage(page: PageDocument) {
    targets.push({
      key: documentKey('page', page.page_uuid), id: page.page_id,
      title: page.page_title, bodyPath: page.body_path,
    })
    page.child_pages.forEach(appendPage)
  }
  for (const book of books) {
    targets.push({
      key: documentKey('book', book.book_uuid), id: book.book_id,
      title: book.book_title, bodyPath: book.body_path,
    })
    book.child_pages.forEach(appendPage)
  }
  return { targets, byKey: new Map(targets.map((target) => [target.key, target])) }
}
