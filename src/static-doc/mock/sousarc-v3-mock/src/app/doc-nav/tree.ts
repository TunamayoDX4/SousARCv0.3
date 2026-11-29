import type { BookDocument, DocumentTarget, PageDocument } from '../documents/types.ts'
import { documentKey, tagKey } from '../documents/targets.ts'

export interface DocumentRow extends DocumentTarget {
  kind: 'book' | 'page' | 'tag'
  depth: number
  rowSpan: number
  hasChildren: boolean
  count?: string
}

export function createDocumentTree(
  books: BookDocument[],
  collapsedKeys: ReadonlySet<string> = new Set(),
) {
  const rows: DocumentRow[] = []
  let maxDepth = 0

  function appendPage(page: PageDocument, depth: number, visible: boolean): number {
    const row: DocumentRow = {
      key: documentKey('page', page.page_uuid),
      kind: 'page',
      title: page.page_title,
      id: page.page_id,
      bodyPath: page.body_path,
      depth,
      rowSpan: 2,
      hasChildren: page.child_pages.length > 0,
    }
    maxDepth = Math.max(maxDepth, depth)
    if (visible) rows.push(row)
    const childRowStart = rows.length
    const childrenVisible = visible && !collapsedKeys.has(row.key)
    const pageCount = 1 + page.child_pages.reduce((total, child) =>
      total + appendPage(child, depth + 1, childrenVisible), 0,
    )
    row.rowSpan = (1 + rows.length - childRowStart) * 2
    row.count = `${page.child_pages.length}/${pageCount}`
    return pageCount
  }

  for (const book of books) {
    const row: DocumentRow = {
      key: documentKey('book', book.book_uuid),
      kind: 'book',
      title: book.book_title,
      id: book.book_id,
      bodyPath: book.body_path,
      depth: 0,
      rowSpan: 2,
      hasChildren: book.child_pages.length > 0 || book['book-tags'].length > 0,
    }
    rows.push(row)
    const childRowStart = rows.length
    const expanded = !collapsedKeys.has(row.key)
    const pageCount = 1 + book.child_pages.reduce((total, page) =>
      total + appendPage(page, 1, expanded), 0,
    )
    const documentCount = pageCount + book['book-tags'].length
    row.count = `${book.child_pages.length}/${pageCount}(${documentCount})`

    if (book['book-tags'].length > 0) maxDepth = Math.max(maxDepth, 1)
    if (expanded) {
      for (const tag of book['book-tags']) {
        rows.push({
          key: tagKey(book.book_uuid, tag.tag_id),
          kind: 'tag',
          title: tag.tag_title,
          id: tag.tag_id,
          depth: 1,
          rowSpan: 2,
          hasChildren: false,
        })
      }
    }
    row.rowSpan = (1 + rows.length - childRowStart) * 2
  }

  return { rows, maxDepth }
}
