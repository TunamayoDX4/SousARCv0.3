import { createContext, Fragment, useContext, useId, useState, type ReactNode } from 'react'
import { CodeBlock } from '../editor/CodeBlock'
import type { ImageSettings } from '../images/types.ts'
import { ImageFigure } from '../images/ImageFigure'
import { documentLink, type OpenDocumentLink } from './documentLink'
import { headerAt, isTableHeader, layoutTable } from './tableGrid.ts'
import { boxLabels, type BlockNode, type CellFormula, type FunctionRegion, type InlineNode, type RealTableCell } from './types.ts'
import type { AnyReferenceNode, InlineReferenceNode } from '../references/types.ts'
import { resultInlines, type Evaluation } from '../functions/values.ts'

const Calculated = createContext<Evaluation>({})

export const DocumentNavigation = createContext<OpenDocumentLink | undefined>(undefined)

const ArchivePreview = createContext(false)

function DocumentImage({ settings, inline }: { settings: ImageSettings; inline?: boolean }) {
  // アーカイブの画像キーは追加先での登録前に画像 API へ渡さない。
  if (!useContext(ArchivePreview)) return <ImageFigure settings={settings} inline={inline} />
  return <span className="transfer-image">［画像］{settings.alt || settings.element_description}</span>
}

function InlineLink({ href, children, linkKey }: { href: string; children: ReactNode; linkKey?: string }) {
  const navigate = useContext(DocumentNavigation)
  if (useContext(ArchivePreview)) return <span className="transfer-link">{children}（{href}）</span>
  const link = documentLink(href)
  if (link?.kind === 'external') return <a href={link.href} target="_blank" rel="noopener noreferrer">{children}</a>
  if (link?.kind === 'document' && navigate) return <a href={href} data-link-key={linkKey} onClick={event => {
    event.preventDefault()
    navigate(link.key, link.anchor)
  }} onAuxClick={event => event.preventDefault()}>{children}</a>
  return <>{children}</>
}

function renderText(text: string): ReactNode {
  if (!text.includes('\n')) return text
  return text.split('\n').map((line, index) =>
    <Fragment key={index}>{index > 0 && <br />}{line}</Fragment>)
}

export function renderInline(nodes: InlineNode<boolean>[], reference?: (node: InlineReferenceNode) => ReactNode,
  inspectable = false): ReactNode {
  const nested = (children: InlineNode<boolean>[]) => renderInline(children, undefined, inspectable)
  return nodes.map((node, index) => {
    switch (node.type) {
      case 'inline_function': return <BodyFunction key={node.key} region={node} />
      case 'inline_reference': return <Fragment key={node.key}>{reference?.(node)}</Fragment>
      case 'inline_image': return <DocumentImage key={node.key ?? index} settings={node} inline />
      case 'text': return <Fragment key={index}>{renderText(node.text)}</Fragment>
      case 'code': return <code key={index}>{renderText(node.text)}</code>
      case 'strong': return <strong key={index}>{nested(node.children)}</strong>
      case 'emphasis': return <em key={index}>{nested(node.children)}</em>
      case 'italic': return <i key={index}>{nested(node.children)}</i>
      case 'small': return <small key={index}>{nested(node.children)}</small>
      case 'strike': return <s key={index}>{nested(node.children)}</s>
      case 'ruby': return <ruby key={index}>{nested(node.children)}<rt>{node.reading}</rt></ruby>
      case 'text_color': return <span key={index} data-text-color={node.color} style={{ color: node.color }}>
        {nested(node.children)}
      </span>
      case 'background_color': return <span key={index} data-background-color={node.color} style={{ backgroundColor: node.color }}>
        {nested(node.children)}
      </span>
      case 'link': return <InlineLink key={index} href={node.href} linkKey={inspectable ? node.key : undefined}>{nested(node.children)}</InlineLink>
    }
  })
}

export function FormulaContent({ evaluation, cellKey, block = false }: { evaluation: Evaluation; cellKey: string; block?: boolean }) {
  if (evaluation.placementIssues?.[cellKey] === 'limit') {
    return <span className="formula-error">この位置では参照の展開上限を超えます</span>
  }
  const value = evaluation.results?.[cellKey]
  if (evaluation.failed || (evaluation.results && !value)) return <span className="formula-error">再計算できません</span>
  if (!value) return <span className="formula-pending" aria-label="計算中">…</span>
  if (value.kind === 'error') return <span className="formula-error">{value.message}</span>
  if (value.kind === 'blocks') {
    return block ? <>{renderBlocks(value.children)}</> : <span className="formula-error">ブロック関数で表示してください</span>
  }
  const content = renderInline(resultInlines(value))
  return block ? <p>{content}</p> : <>{content}</>
}

function BodyFunction({ region, block = false }: { region: FunctionRegion; block?: boolean }) {
  const Wrapper = block ? 'div' : 'span'
  return <Wrapper className="reader-function" data-source-key={region.key}>
    {region.outputs.map(output =>
      <Wrapper key={output.key} className="reader-function-output" data-anchor={output.key}>
        <CalculatedFormula cellKey={output.key} formula={output.formula} block={block} />
      </Wrapper>)}
  </Wrapper>
}

function TransferFormula({ source, input }: { source: string; input: NonNullable<CellFormula['input']> }) {
  const [open, setOpen] = useState(false)
  const label = input.kind === 'import' ? '輸入' : '取寄'
  return <span className="transfer-formula">
    <button type="button" aria-expanded={open} aria-label={label + 'の指定'}
      onClick={() => setOpen(!open)}>［{label}］</button><code>{source}</code>
    {open && <span className="transfer-input">適用後に参照先を確認して計算します。
      <code>{JSON.stringify(input, null, 2)}</code>
    </span>}
  </span>
}

function CalculatedFormula({ cellKey, formula, block }: { cellKey: string; formula: CellFormula; block?: boolean }) {
  const evaluation = useContext(Calculated)
  if (useContext(ArchivePreview) && formula.input) {
    return <TransferFormula source={formula.source} input={formula.input} />
  }
  return <FormulaContent evaluation={evaluation} cellKey={cellKey} block={block} />
}

function Table({ node, root }: { node: Extract<BlockNode<boolean>, { type: 'table' }>; root?: Root }) {
  const instance = useId()
  const tabId = root?.tabId
  const { metadata, settings } = node.header
  const position = settings.header_position ?? 'none'
  const layout = layoutTable(node.body.rows.map(row =>
    row.cols.filter((cell): cell is RealTableCell<boolean> => cell.type !== 'dummy')), cell => cell)
  const id = tabId === undefined ? `embedded-table-${instance}` : `reader-anchor-${tabId}-${metadata.key}`
  const headerId = (row: number, col: number) => `${id}-header-${row}-${col}`
  const rows = layout.byRow.map((owners, row) => (
    <tr key={row}>
      {owners.map(({ cell, col, rowspan, colspan }) => {
        const spans = { rowSpan: rowspan, colSpan: colspan }
        if (cell.type === 'table_cell' && isTableHeader(position, row, col)) {
          return <th key={col} id={headerId(row, col)} {...spans} scope={position === 'first_row' ? 'col' : 'row'}
            data-source-key={root?.inspectable ? cell.key : undefined}>
            {renderInline(cell.children, root?.reference, root?.inspectable)}
          </th>
        }
        const header = headerAt(layout, position, row, col)
        return <td key={col} {...spans} headers={header && headerId(header.row, header.col)}
          data-source-key={root?.inspectable && cell.type === 'table_cell' ? cell.key : undefined}
          data-anchor={root?.inspectable && cell.type === 'function_cell' ? cell.key : undefined}>
          {cell.type === 'function_cell' ? <CalculatedFormula cellKey={cell.key} formula={cell.formula} /> : renderInline(cell.children, root?.reference, root?.inspectable)}
        </td>
      })}
    </tr>
  ))
  const hasHead = position === 'first_row' && rows.length > 0
  return <div className="reader-table" role="region" aria-label={metadata.display_name ?? '表'}
    id={id} data-anchor={tabId === undefined ? undefined : metadata.key} data-table-id={metadata.id}
    data-table-name={metadata.display_name} data-table-description={metadata.description}
    data-table-header-position={position} tabIndex={0}>
    <table data-header-position={position}>
      {metadata.display_name && <caption>{metadata.display_name}</caption>}
      {hasHead && <thead>{rows[0]}</thead>}
      <tbody>{hasHead ? rows.slice(1) : rows}</tbody>
    </table>
  </div>
}

type Root = { tabId: number | string; inspectable?: boolean; reference: (node: AnyReferenceNode) => ReactNode }

function renderBlocks(nodes: BlockNode<boolean>[], root?: Root): ReactNode {
  return nodes.map((node, index) => {
    // Different projections may include the same section or table more than once.
    const key = !root ? index : node.type === 'section' ? node.anchor : node.type === 'table' ? node.header.metadata.key : index
    return <Fragment key={key}>{renderBlock(node, root)}</Fragment>
  })
}

function renderBlock(node: BlockNode<boolean>, root?: Root): ReactNode {
  switch (node.type) {
    case 'block_function': return <BodyFunction region={node} block />
    case 'block_reference': return root?.reference(node)
    case 'section': {
      const Heading = `h${node.heading.level}` as const
      return (
        <section className="reader-section" id={root && `reader-anchor-${root.tabId}-${node.anchor}`} data-anchor={root && node.anchor}>
          <Heading className="reader-heading">{node.heading.title}</Heading>
          {node.children.length > 0 && <details className="reader-section-content" open>
            <summary aria-label={`「${node.heading.title}」の本文`} />
            <div className="reader-section-body">{renderBlocks(node.children, root)}</div>
          </details>}
        </section>
      )
    }
    case 'paragraph': return <p data-source-key={root?.inspectable ? node.key : undefined}>{renderInline(node.children, root?.reference, root?.inspectable)}</p>
    case 'image': return <DocumentImage settings={node} />
    case 'code_block': return <CodeBlock language={node.language} text={node.text} />
    case 'horizontal_rule': return <hr />
    case 'quote': return <blockquote>{renderBlocks(node.children, root)}</blockquote>
    case 'collapse': return <details className="reader-frame reader-collapse" open={!node.default_close}>
      <summary className="reader-frame-title">{node.title ?? '詳細'}</summary>
      <div className="reader-frame-body">{renderBlocks(node.children, root)}</div>
    </details>
    case 'box': {
      const title = node.title ?? (node.kind === 'plain' ? null : boxLabels[node.kind])
      return <div className="reader-frame reader-box" data-kind={node.kind}>
        {title && <div className="reader-frame-title">{title}</div>}
        <div className="reader-frame-body">{renderBlocks(node.children, root)}</div>
      </div>
    }
    case 'list': {
      const List = node.ordered ? 'ol' : 'ul'
      return <List>{node.children.map((item, index) => <li key={index}>{renderBlocks(item.children, root)}</li>)}</List>
    }
    case 'table': return <Table node={node} root={root} />
  }
}

export function DocumentBlocks({ blocks, root, evaluation, onDocumentLink, archivePreview = false }: {
  blocks: BlockNode<boolean>[]; root?: Root; evaluation?: Evaluation; onDocumentLink?: OpenDocumentLink; archivePreview?: boolean
}) {
  return <DocumentNavigation.Provider value={onDocumentLink}>
    <ArchivePreview.Provider value={archivePreview}>
      <Calculated.Provider value={evaluation ?? { failed: true }}>
        {renderBlocks(blocks, root)}
      </Calculated.Provider>
    </ArchivePreview.Provider>
  </DocumentNavigation.Provider>
}
