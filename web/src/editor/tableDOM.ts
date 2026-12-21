import { parseClipboardImage } from './imageSettings.ts'
import { DOMParser, Fragment, type Schema } from 'prosemirror-model'

const editorFiller = 'br.ProseMirror-trailingBreak,img.ProseMirror-separator:not([src])'

export function parseSpans(dom: HTMLElement) {
  function span(name: string) {
    const raw = dom.getAttribute(name)
    if (raw === null) return 1
    return /^\d+$/.test(raw.trim()) ? Number(raw) : NaN
  }
  return { rowspan: span('rowspan'), colspan: span('colspan') }
}

export function tableDOMAttrs(dom: HTMLElement) {
  const table = dom as HTMLTableElement
  // Reject blocks which cannot be represented in a v9 cell before schema fitting
  // can silently move or drop their contents. SSDF image figures carry their metadata.
  const inline = 'br,span,strong,b,em,i,small,s,strike,del,a,code,ruby,rt,rp'
  const allowed = 'p,div,figure,figcaption,' + inline
  const unsupported = Array.from(table.querySelectorAll('td *,th *')).some(el => {
    if (el.matches(editorFiller)) return false
    if (!el.matches(allowed) || el.matches('div[data-frame]')) return true
    // A block nested in an inline wrapper cannot be flattened without losing
    // its line boundary or its wrapper. Legacy figures occur at block boundaries.
    if (el.matches('figcaption')) return !el.parentElement?.matches('figure')
    if (el.matches('figure')) return !el.parentElement?.matches('td,th,p,div')
    return el.matches('p,div') && !el.parentElement?.matches('td,th,p,div,figure')
  })
  const unsupportedCaption = Array.from(table.querySelectorAll('caption *')).some(el => !el.matches(inline) || el.matches('[data-ssdf-image],[data-ssdf-reference]'))
  if (unsupported || unsupportedCaption || table.querySelector('table') ||
      table.querySelectorAll('caption').length > 1 ||
      Array.from(table.querySelectorAll('figure, [data-ssdf-image]')).some(image =>
        !['FIGURE', 'SPAN'].includes(image.tagName) || !parseClipboardImage(image.getAttribute('data-ssdf-image') ?? undefined))) {
    return { headerPosition: 'unsupported' }
  }
  return { headerPosition: table.dataset.headerPosition ?? null,
    tableId: table.dataset.tableId ?? null, description: table.dataset.tableDescription ?? null }
}

// Split block boundaries before parsing. Parsing directly into an inline
// textblock would collapse adjacent paragraphs and discard legacy block images.
function cellLines(container: HTMLElement): HTMLElement[] {
  const doc = container.ownerDocument
  const lines: HTMLElement[] = []
  let current = doc.createElement('div')
  function flush() {
    if (!current.childNodes.length) return
    lines.push(current)
    current = doc.createElement('div')
  }
  function imageSpan(figure: HTMLElement) {
    const span = doc.createElement('span')
    span.setAttribute('data-ssdf-image', figure.getAttribute('data-ssdf-image')!)
    return span
  }
  const hasBlocks = Array.from(container.children).some(el => el.matches('p,div,figure'))
  for (const child of Array.from(container.childNodes)) {
    if (child.nodeType === 1 && (child as Element).matches('p,div,figure')) {
      flush()
      const block = child as HTMLElement
      if (block.matches('figure')) {
        const line = doc.createElement('div')
        line.appendChild(imageSpan(block))
        lines.push(line)
      } else lines.push(...cellLines(block))
    } else if (!(hasBlocks && child.nodeType === 3 && !child.textContent?.trim())) {
      current.appendChild(child.cloneNode(true))
    }
  }
  flush()
  return lines.length ? lines : [current]
}

// Native HTML permits several row groups. Read them as one logical table before
// ProseMirror's schema fitter can turn a second tbody/tfoot into a second table.
export function tableDOMContent(dom: globalThis.Node, schema: Schema) {
  const table = dom as HTMLTableElement
  const n = schema.nodes
  if (tableDOMAttrs(table).headerPosition === 'unsupported') return Fragment.from(n.table_body.create())
  const parser = new DOMParser(schema, [
    { tag: editorFiller, ignore: true },
    // Other editors also use a solitary, unmarked BR to hold an empty cell open.
    { tag: ':is(td,th,p,div) > br:only-child', ignore: true,
      getAttrs: br => br.parentElement?.textContent?.trim() ? false : null },
    ...DOMParser.fromSchema(schema).rules,
  ])
  const rows = Array.from(table.rows, tr => n.table_row.create(null, Array.from(tr.cells, td => {
    const type = td.tagName === 'TH' ? n.table_header : n.table_cell
    const target = type.create({ ...parseSpans(td), scope: td.scope || 'row' })
    const preserveWhitespace = !!(table.closest('[data-pm-slice]') || td.querySelector('[data-ssdf-text]'))
    const content = cellLines(td).flatMap((line, index) => [
      ...(index ? [n.hard_break.create()] : []),
      ...parser.parse(line, { topNode: target, preserveWhitespace }).children.map(node =>
        node.type === n.inline_image || node.type === n.inline_reference ? node.mark([]) : node),
    ])
    return target.copy(Fragment.fromArray(content))
  })))
  const body = n.table_body.create(null, rows)
  const label = table.caption?.textContent
  const caption = table.caption && n.caption.create(null, label ? schema.text(label) : null)
  return Fragment.fromArray(caption ? [caption, body] : [body])
}
