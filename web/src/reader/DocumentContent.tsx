import { createContext, Fragment, useContext, type ReactNode } from 'react'
import { CodeBlock } from '../editor/CodeBlock'
import { documentLink, type OpenDocumentLink } from './documentLink'
import type { BlockNode, DocumentBody, InlineNode, TableRow } from './types.ts'

const DocumentNavigation = createContext<OpenDocumentLink | undefined>(undefined)

function InlineLink({ href, children }: { href: string; children: ReactNode }) {
  const navigate = useContext(DocumentNavigation)
  const link = documentLink(href)
  if (link?.kind === 'external') return <a href={link.href} target="_blank" rel="noopener noreferrer">{children}</a>
  if (link?.kind === 'document' && navigate) return <a href={href} onClick={event => {
    event.preventDefault()
    navigate(link.key, link.anchor)
  }} onAuxClick={event => event.preventDefault()}>{children}</a>
  return <>{children}</>
}

function renderInline(nodes: InlineNode<boolean>[]): ReactNode {
  return nodes.map((node, index) => {
    switch (node.type) {
      case 'text': return node.text
      case 'code': return <code key={index}>{node.text}</code>
      case 'strong': return <strong key={index}>{renderInline(node.children)}</strong>
      case 'emphasis': return <em key={index}>{renderInline(node.children)}</em>
      case 'italic': return <i key={index}>{renderInline(node.children)}</i>
      case 'small': return <small key={index}>{renderInline(node.children)}</small>
      case 'strike': return <s key={index}>{renderInline(node.children)}</s>
      case 'link': return <InlineLink key={index} href={node.href}>{renderInline(node.children)}</InlineLink>
    }
  })
}

function renderRow(row: TableRow<boolean>, index: number, columnHeaders = false) {
  return (
    <tr key={index}>
      {row.children.map((cell, column) => cell.header ? (
        <th key={column} scope={columnHeaders ? 'col' : 'row'}>{renderInline(cell.children)}</th>
      ) : <td key={column}>{renderInline(cell.children)}</td>)}
    </tr>
  )
}

function renderBlocks(nodes: BlockNode<boolean>[], tabId: number | string): ReactNode {
  return nodes.map((node, index) => (
    <Fragment key={'anchor' in node ? node.anchor : index}>{renderBlock(node, tabId)}</Fragment>
  ))
}

function renderBlock(node: BlockNode<boolean>, tabId: number | string): ReactNode {
  switch (node.type) {
    case 'section': {
      const Heading = `h${node.heading.level}` as const
      return (
        <section className="reader-section" id={`reader-anchor-${tabId}-${node.anchor}`} data-anchor={node.anchor}>
          <Heading className="reader-heading">{node.heading.title}</Heading>
          {renderBlocks(node.children, tabId)}
        </section>
      )
    }
    case 'paragraph': return <p>{renderInline(node.children)}</p>
    case 'code_block': return <CodeBlock language={node.language} text={node.text} />
    case 'quote': return <blockquote>{renderBlocks(node.children, tabId)}</blockquote>
    case 'list': {
      const List = node.ordered ? 'ol' : 'ul'
      return <List>{node.children.map((item, index) => <li key={index}>{renderBlocks(item.children, tabId)}</li>)}</List>
    }
    case 'table': {
      const first = node.children[0]
      const hasHeader = first?.children.length > 0 && first.children.every(cell => cell.header)
      return (
        <div className="reader-table" role="region" aria-label={node.caption ?? '表'}
          id={`reader-anchor-${tabId}-${node.anchor}`} data-anchor={node.anchor} tabIndex={0}>
          <table>
            {node.caption && <caption>{node.caption}</caption>}
            {hasHeader && <thead>{renderRow(first, 0, true)}</thead>}
            <tbody>{node.children.slice(hasHeader ? 1 : 0).map((row, index) => renderRow(row, index))}</tbody>
          </table>
        </div>
      )
    }
  }
}

export function DocumentContent({ body, tabId, onDocumentLink }: {
  body: DocumentBody<boolean>; tabId: number | string; onDocumentLink?: OpenDocumentLink
}) {
  return <DocumentNavigation.Provider value={onDocumentLink}>
    <div className="reader-content">{renderBlock(body['doc-root'], tabId)}</div>
  </DocumentNavigation.Provider>
}
