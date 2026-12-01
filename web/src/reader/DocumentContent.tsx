import { Fragment, useLayoutEffect, useRef, type ReactNode } from 'react'
import type { BlockNode, DocumentBody, InlineNode, TableRow } from './types.ts'

function renderInline(nodes: InlineNode[]): ReactNode {
  return nodes.map((node, index) => {
    switch (node.type) {
      case 'text': return node.text
      case 'code': return <code key={index}>{node.text}</code>
      case 'strong': return <strong key={index}>{renderInline(node.children)}</strong>
      case 'emphasis': return <em key={index}>{renderInline(node.children)}</em>
    }
  })
}

function renderRow(row: TableRow, index: number, columnHeaders = false) {
  return (
    <tr key={index}>
      {row.children.map((cell, column) => cell.header ? (
        <th key={column} scope={columnHeaders ? 'col' : 'row'}>{renderInline(cell.children)}</th>
      ) : <td key={column}>{renderInline(cell.children)}</td>)}
    </tr>
  )
}

function renderBlocks(nodes: BlockNode[]): ReactNode {
  return nodes.map((node, index) => (
    <Fragment key={'anchor' in node ? node.anchor : index}>{renderBlock(node)}</Fragment>
  ))
}

function renderBlock(node: BlockNode): ReactNode {
  switch (node.type) {
    case 'section': {
      const Heading = `h${node.heading.level}` as const
      return (
        <section className="reader-section" id={node.anchor} data-anchor={node.anchor}>
          <Heading className="reader-heading">{node.heading.title}</Heading>
          {renderBlocks(node.children)}
        </section>
      )
    }
    case 'paragraph': return <p>{renderInline(node.children)}</p>
    case 'quote': return <blockquote>{renderBlocks(node.children)}</blockquote>
    case 'list': {
      const List = node.ordered ? 'ol' : 'ul'
      return <List>{node.children.map((item, index) => <li key={index}>{renderBlocks(item.children)}</li>)}</List>
    }
    case 'table': {
      const first = node.children[0]
      const hasHeader = first?.children.length > 0 && first.children.every(cell => cell.header)
      return (
        <div className="reader-table" role="region" aria-label={node.caption ?? '表'}
          id={node.anchor} data-anchor={node.anchor} tabIndex={0}>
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

export function DocumentContent({ body, anchor }: { body: DocumentBody; anchor: string | null }) {
  const content = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => {
    if (anchor === null) return
    const target = content.current?.querySelector(`[data-anchor="${CSS.escape(anchor)}"]`)
    target?.scrollIntoView({ block: 'start', inline: 'nearest' })
  }, [body, anchor])

  return <div className="reader-content" ref={content}>{renderBlock(body['doc-root'])}</div>
}
