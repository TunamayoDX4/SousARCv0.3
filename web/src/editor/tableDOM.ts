import { DOMParser, Fragment, type Schema } from 'prosemirror-model'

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
  // Nested blocks cannot be represented by a v4 inline-only cell. Mark the entire
  // import for rejection before PM's fitting can move those blocks outside the table.
  if (table.querySelector('table, img, hr, video, audio, iframe, object, embed, canvas, svg, math, input, textarea') || table.querySelectorAll('caption').length > 1) return { headerPosition: 'unsupported' }
  for (const row of Array.from(table.rows)) {
    for (const td of Array.from(row.cells)) {
      if (td.querySelector('br') && td.textContent?.trim()) return { headerPosition: 'unsupported' }
      const blocks = td.querySelectorAll('p,div,ul,ol,blockquote,pre,h1,h2,h3,h4,h5,h6')
      if (blocks.length && (blocks.length !== 1 || !blocks[0].matches('p,div') ||
          Array.from(td.childNodes).some(child => child !== blocks[0] && child.textContent?.trim()))) {
        return { headerPosition: 'unsupported' }
      }
    }
  }
  return { headerPosition: table.dataset.headerPosition ?? null }
}

// Native HTML permits several row groups. Read them as one logical table before
// ProseMirror's schema fitter can turn a second tbody/tfoot into a second table.
export function tableDOMContent(dom: globalThis.Node, schema: Schema) {
  const table = dom as HTMLTableElement
  const n = schema.nodes
  const parser = DOMParser.fromSchema(schema)
  const rows = Array.from(table.rows, tr => n.table_row.create(null, Array.from(tr.cells, td => {
    const type = td.tagName === 'TH' ? n.table_header : n.table_cell
    const target = type.create({ ...parseSpans(td), scope: td.scope || 'row' })
    return parser.parse(td, { topNode: target, preserveWhitespace: true })
  })))
  const body = n.table_body.create(null, rows)
  const label = table.caption?.textContent
  const caption = table.caption && n.caption.create(null, label ? schema.text(label) : null)
  return Fragment.fromArray(caption ? [caption, body] : [body])
}
