import type { ReactNode } from 'react'
import '../../style/DocumentViewer.css'
import type { BlockNode, DocumentBody, InlineNode, TableRowNode } from './types.ts'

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

function renderRow(row: TableRowNode, index: number, columnHeaders = false): ReactNode {
  return (
    <tr key={index}>
      {row.children.map((cell, cellIndex) => cell.header ? (
        <th key={cellIndex} scope={columnHeaders ? 'col' : 'row'}>{renderInline(cell.children)}</th>
      ) : <td key={cellIndex}>{renderInline(cell.children)}</td>)}
    </tr>
  )
}

function renderBlock(node: BlockNode, index = 0): ReactNode {
  switch (node.type) {
    case 'section': {
      const Heading = `h${node.heading.level}` as const
      return (
        <section className="doc-section" key={index}>
          <Heading className={`doc-heading doc-heading--level-${node.heading.level}`}>
            {node.heading.title}
          </Heading>
          {node.children.map(renderBlock)}
        </section>
      )
    }
    case 'paragraph': return <p key={index}>{renderInline(node.children)}</p>
    case 'quote': return <blockquote key={index}>{node.children.map(renderBlock)}</blockquote>
    case 'list': {
      const List = node.ordered ? 'ol' : 'ul'
      return (
        <List key={index}>
          {node.children.map((item, itemIndex) => <li key={itemIndex}>{item.children.map(renderBlock)}</li>)}
        </List>
      )
    }
    case 'table': {
      const first = node.children[0]
      const hasHeader = first?.children.length > 0 && first.children.every((cell) => cell.header)
      return (
        <div key={index} className="doc-table-scroll" role="region"
          aria-label={node.caption ?? '表'} tabIndex={0}>
          <table>
            {node.caption && <caption>{node.caption}</caption>}
            {hasHeader && <thead>{renderRow(first, 0, true)}</thead>}
            <tbody>{node.children.slice(hasHeader ? 1 : 0).map((row, rowIndex) => renderRow(row, rowIndex))}</tbody>
          </table>
        </div>
      )
    }
  }
}

function DocumentContent({ document, showRootHeading = true }: {
  document: DocumentBody
  showRootHeading?: boolean
}) {
  const root = document['doc-root']
  return (
    <div className="doc-content">
      {showRootHeading ? renderBlock(root) : <section className="doc-section">{root.children.map(renderBlock)}</section>}
    </div>
  )
}

export default DocumentContent
