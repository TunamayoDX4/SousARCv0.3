import { Fragment, useState } from 'react'
import { createDocumentTree } from './tree.ts'
import type { BookDocument } from '../documents/types.ts'

interface DocTreeProps {
  books: BookDocument[]
  workshopTitle: string
  selectedKey: string | null
  onOpenDocument: (key: string) => void
}

function DocTree({ books, workshopTitle, selectedKey, onOpenDocument }: DocTreeProps) {
  const [collapsedKeys, setCollapsedKeys] = useState<Set<string>>(() => new Set())
  const { rows, maxDepth } = createDocumentTree(books, collapsedKeys)

  function toggleDocument(key: string) {
    setCollapsedKeys((previous) => {
      const next = new Set(previous)
      if (next.has(key)) {
        next.delete(key)
      } else {
        next.add(key)
      }
      return next
    })
  }

  return (
    <table className="tree-table" aria-label={`${workshopTitle}の文書ツリー`}>
      <tbody>
        {rows.map((row) => (
          <Fragment key={row.key}>
            <tr>
              <td rowSpan={row.rowSpan} className={`doc-head ${row.kind}`}
                data-tag-scope={row.kind === 'tag' ? 'book-local' : undefined}>
                {row.hasChildren && (
                  <button type="button" className="doc-toggle"
                    aria-expanded={!collapsedKeys.has(row.key)}
                    aria-label={`${row.title}を${collapsedKeys.has(row.key) ? '展開する' : '折りたたむ'}`}
                    data-tooltip={collapsedKeys.has(row.key) ? '子要素を展開' : '子要素を折りたたむ'}
                    data-tooltip-side="right" data-tooltip-align="start"
                    onClick={() => toggleDocument(row.key)} />
                )}
              </td>
              <td colSpan={maxDepth - row.depth + 1} className={`doc-banner ${row.kind}`}
                data-tag-scope={row.kind === 'tag' ? 'book-local' : undefined}>
                {row.kind === 'tag' ? (
                  <span className="doc-title">{row.title}</span>
                ) : (
                  <button type="button" className="doc-open"
                    aria-label={`${row.title}を開く`}
                    aria-current={row.key === selectedKey ? 'page' : undefined}
                    aria-controls="document-body" onClick={() => onOpenDocument(row.key)}>
                    <span className="doc-title">{row.title}</span>
                    {row.count !== undefined && (
                      <span className={`doc-count ${row.kind}`} aria-hidden="true">{row.count}</span>
                    )}
                  </button>
                )}
              </td>
              <td rowSpan={2} className="doc-knob">
                <svg width="calc(2rem / 3)" height="1rem" viewBox="0 0 16 20"
                  fill="currentColor" aria-hidden="true">
                  <circle cx="5" cy="4" r="1.5" />
                  <circle cx="11" cy="4" r="1.5" />
                  <circle cx="5" cy="10" r="1.5" />
                  <circle cx="11" cy="10" r="1.5" />
                  <circle cx="5" cy="16" r="1.5" />
                  <circle cx="11" cy="16" r="1.5" />
                </svg>
              </td>
            </tr>
            <tr>
              <td colSpan={maxDepth - row.depth + 1} className={`doc-id ${row.kind}`}
                data-tag-scope={row.kind === 'tag' ? 'book-local' : undefined}>
                {row.id}
              </td>
            </tr>
          </Fragment>
        ))}
      </tbody>
    </table>
  )
}

export default DocTree
