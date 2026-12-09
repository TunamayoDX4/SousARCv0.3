import type { ReactNode } from 'react'
import { collectionFieldLabels, defaultCollectionDefinitions } from './collectionConfig.ts'
import { sortCollection } from './collectionOrder.ts'
import type { CollectionField, CollectionItem, DocumentCollectionProps } from './collectionTypes.ts'
import { DocumentOverview, useOverview } from './Overview.tsx'
import type { Entry } from './types.ts'
import { useCollectionReorder } from './useCollectionReorder.ts'
import './document-collection.css'

const kinds = { book: 'Book', page: 'Page', tag: 'Tag' }
const tagScopes = { global: 'Global Tag', workshop: 'WorkShop Local Tag', book: 'Book Local Tag' }

function entryKind(entry: Entry) {
  return entry.scope ? tagScopes[entry.scope] : kinds[entry.kind]
}

function entryId(entry: Entry) {
  return entry.id || `@${entry.key}`
}

function CollectionOverview({ markdown, onDocumentLink }: {
  markdown: string; onDocumentLink: DocumentCollectionProps['onDocumentLink']
}) {
  const overview = useOverview(markdown)
  return <DocumentOverview overview={overview} onDocumentLink={onDocumentLink} />
}

function CollectionTags({ tags, onOpen }: { tags: Entry[]; onOpen?: DocumentCollectionProps['onOpen'] }) {
  return <ul className="reader-document-tags document-collection-tags" aria-label={collectionFieldLabels.tags}>
    {tags.map(tag => {
      const content = <>{tag.title} <small>{entryKind(tag)}</small></>
      return <li key={tag.key}>
        {onOpen
          ? <button type="button" title={entryId(tag)} onClick={() => onOpen(tag)}>{content}</button>
          : content}
      </li>
    })}
  </ul>
}

export function DocumentCollection({ collection, layout, sort, label, definition = defaultCollectionDefinitions[layout],
  onOpen, onDocumentLink, onReorder }: DocumentCollectionProps) {
  const fields = [...new Set(definition.fields)]
  const showTitle = fields.includes('title')
  const cardFields = fields.filter(field => field !== 'title')
  const open = definition.actions.includes('open') ? onOpen : undefined
  const openBody = definition.actions.includes('open-body')
  const showHandles = definition.actions.includes('reorder')
  const canReorder = showHandles && sort === 'manual' && onReorder
  const reorder = useCollectionReorder(canReorder ? collection : null, layout, onReorder)
  const items = sortCollection(collection.items, sort)

  function fieldContent(field: CollectionField, item: CollectionItem): ReactNode {
    const { entry } = item
    switch (field) {
      case 'kind': return entryKind(entry)
      case 'title': return open
        ? <button type="button" className="document-collection-title" data-collection-open
          aria-label={`${entry.title} ${entryId(entry)}`} onClick={() => open(entry)}>
          {entry.title}
        </button>
        : entry.title
      case 'id': return entryId(entry)
      case 'path': return item.path ? (
        open
          ? <button type="button" className="document-collection-path" onClick={() => open(entry)}>{item.path}</button>
          : <span className="document-collection-path">{item.path}</span>
      ) : null
      case 'summary': return item.short_summary ? <p className="document-collection-summary">{item.short_summary}</p> : null
      case 'tags': return item.tags.length ? <CollectionTags tags={item.tags} onOpen={open} /> : null
      case 'overview': return item.overview_markdown
        ? <CollectionOverview markdown={item.overview_markdown} onDocumentLink={onDocumentLink} /> : null
      case 'snippet': return item.snippet ? <p className="document-collection-snippet">{item.snippet}</p> : null
    }
  }

  function handle(entry: Entry) {
    if (!showHandles) return null
    const props = reorder.handleProps(entry.key)
    return <button type="button" className="document-collection-reorder document-kind-colors"
      data-kind={entry.kind} disabled={!props} {...props} aria-label={`${entry.title}の並べ替え`}
      aria-keyshortcuts={props ? 'Alt+ArrowUp Alt+ArrowDown' : undefined}
      title={props ? 'ドラッグまたは Alt+↑ / Alt+↓ で並べ替え' : '現在の表示では並べ替えできません'}>
      <span aria-hidden="true">⠿</span>
    </button>
  }

  function bodyButton(entry: Entry) {
    return <button type="button" className="document-collection-open-body" onClick={() => onOpen(entry)}>本文を開く</button>
  }

  return <div className="document-collection" {...reorder.surfaceProps}>
    {(reorder.hasHandles || reorder.message) && <p className="document-collection-status" role="status">
      {!reorder.message?.error && reorder.message?.text}
    </p>}
    {reorder.message?.error && <p className="document-collection-status" role="alert">{reorder.message.text}</p>}
    {items.length === 0 ? <p className="document-collection-empty">{label}はありません。</p> : layout === 'list' ? (
      <div className="document-collection-scroll" role="region" aria-label={`${label}の表`} tabIndex={0}>
        <table className="document-collection-table">
          <caption className="document-collection-visually-hidden">{label}</caption>
          <thead>
            <tr>
              {showHandles && <th scope="col"><span className="document-collection-visually-hidden">並べ替え</span></th>}
              {fields.map(field => <th scope="col" key={field}>
                <span className="document-collection-visually-hidden">{collectionFieldLabels[field]}</span>
              </th>)}
              {openBody && <th scope="col"><span className="document-collection-visually-hidden">操作</span></th>}
            </tr>
          </thead>
          <tbody>
            {items.map(item => <tr key={item.entry.key} data-kind={item.entry.kind} data-collection-key={item.entry.key}>
              {showHandles && <td className="document-collection-grip-cell">{handle(item.entry)}</td>}
              {fields.map(field => {
                const Cell = field === 'title' ? 'th' : 'td'
                return <Cell key={field} scope={field === 'title' ? 'row' : undefined} data-field={field}>
                  {fieldContent(field, item) ?? '—'}
                </Cell>
              })}
              {openBody && <td>{bodyButton(item.entry)}</td>}
            </tr>)}
          </tbody>
        </table>
      </div>
    ) : (
      <div className="document-collection-cards" data-layout={layout}>
        {items.map(item => <article className="document-collection-card" aria-label={item.entry.title}
          key={item.entry.key} data-kind={item.entry.kind} data-collection-key={item.entry.key}>
          {(showTitle || showHandles) && <header className="document-collection-card-header document-kind-colors"
            data-kind={item.entry.kind}>
            {handle(item.entry)}
            {showTitle && <h3>{fieldContent('title', item)}</h3>}
          </header>}
          <div className="document-collection-card-body">
            {cardFields.map(field => {
              const content = fieldContent(field, item)
              return content === null ? null : <div key={field} data-field={field}>{content}</div>
            })}
            {openBody && bodyButton(item.entry)}
          </div>
        </article>)}
      </div>
    )}
  </div>
}
