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
  if (table.querySelector('table, section, div[data-frame], img:not(.ProseMirror-separator), img[src], hr, video, audio, iframe, object, embed, canvas, svg, math, input, textarea, ul, ol, blockquote, pre, h1, h2, h3, h4, h5, h6') ||
      table.querySelectorAll('caption').length > 1 ||
      Array.from(table.querySelectorAll('figure')).some(figure => !parseClipboardImage(figure.dataset.ssdfImage))) {
    return { headerPosition: 'unsupported' }
  }
  return { headerPosition: table.dataset.headerPosition ?? null,
    tableId: table.dataset.tableId ?? null, description: table.dataset.tableDescription ?? null }
}

// Native HTML permits several row groups. Read them as one logical table before
// ProseMirror's schema fitter can turn a second tbody/tfoot into a second table.
export function tableDOMContent(dom: globalThis.Node, schema: Schema) {
  const table = dom as HTMLTableElement
  const n = schema.nodes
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
    return parser.parse(td, { topNode: target, preserveWhitespace })
  })))
  const body = n.table_body.create(null, rows)
  const label = table.caption?.textContent
  const caption = table.caption && n.caption.create(null, label ? schema.text(label) : null)
  return Fragment.fromArray(caption ? [caption, body] : [body])
}
