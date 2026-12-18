import { createRoot } from 'react-dom/client'
import { GapCursor } from 'prosemirror-gapcursor'
import { undoDepth } from 'prosemirror-history'
import { TextSelection } from 'prosemirror-state'
import { EditorView } from 'prosemirror-view'
import { EditorContextMenu } from '../../../src/editor/EditorContextMenu.tsx'
import { newKey } from '../../../src/editor/schema.ts'
import { createEditorState } from '../../../src/editor/state.ts'
import { tableAxisActions } from '../../../src/editor/tableAxis.ts'
import type { BlockNode, TableCell, TableCellHandle, TableNode } from '../../../src/reader/types.ts'
import 'prosemirror-view/style/prosemirror.css'
import 'prosemirror-gapcursor/style/gapcursor.css'
import '../../../src/reader/document.css'
import '../../../src/editor/richtext.css'
import '../../../src/editor/tableHover.css'

type Block = BlockNode<true>
const text = (text: string) => ({ type: 'text' as const, text, key: newKey() })
const paragraph = (value: string): Block => ({ type: 'paragraph', key: newKey(), children: [text(value)] })
const rule = (): Block => ({ type: 'horizontal_rule', key: newKey() })
const cell = (value: string, span: Pick<TableCell, 'rowspan' | 'colspan'> = {}): TableCell<true> =>
  ({ type: 'table_cell', key: newKey(), children: [{ type: 'paragraph', key: newKey(), children: value ? [text(value)] : [] }], ...span })
const row = (cols: TableCellHandle<true>[]) => ({ type: 'table_row' as const, key: newKey(), cols })
const list = (ordered: boolean, ...items: Block[][]): Block => ({
  type: 'list', key: newKey(), ordered,
  children: items.map(children => ({ type: 'list_item', key: newKey(), children })),
})
const table: TableNode<true> = {
  type: 'table', header: { metadata: { key: newKey(), display_name: 'Table caption' }, settings: { header_position: 'first_row' } },
  body: { rows: [
    row([cell('Header A', { colspan: 2 }), { type: 'dummy', count: 1 }, cell('Header B')]),
    row([cell('Cell C', { rowspan: 2 }), cell('Cell D'), cell('Cell E')]),
    row([{ type: 'dummy', count: 1 }, cell('Cell F', { colspan: 2 }), { type: 'dummy', count: 1 }]),
  ] },
}
const wrappedCell = 'Words that wrap onto several lines inside the same table cell'
const examples: Record<string, Block[]> = {
  prose: [
    paragraph('Body paragraph'), { type: 'quote', key: newKey(), children: [paragraph('Quote paragraph')] },
    table, rule(), rule(),
  ],
  table: [table],
  arrows: [paragraph('Before table'), {
    type: 'quote', key: newKey(), children: [{
      ...table, body: { rows: [
        [cell('Header A'), cell('Header B')], [cell('abc\ndef'), cell(wrappedCell)], [cell('Cell C'), cell('')],
      ].map(row) },
    }],
  }, paragraph('After table')],
  lists: [
    list(false, [paragraph('Bullet first')], [paragraph('Bullet second')]),
    list(true, [paragraph('Number first')], [paragraph('Number second'), table]),
  ],
  nested: [list(false,
    [paragraph('Parent'), list(true, [paragraph('Alpha')], [paragraph('Beta')])],
    [paragraph('Tail')],
  )],
}
const state = createEditorState({
  schema_version: 9,
  'doc-root': {
    type: 'section', anchor: newKey(), heading: { level: 1, title: 'Body heading' },
    children: examples[location.search.slice(1)],
  },
})
const view = new EditorView(document.querySelector('.richtext-stage'), {
  state, attributes: { class: 'reader-content richtext-body', role: 'textbox', 'aria-label': '本文' },
})
createRoot(document.getElementById('menu')!).render(<EditorContextMenu view={view} axisActions={tableAxisActions} />)

function select(selection: TextSelection | GapCursor) {
  view.focus()
  view.dispatch(view.state.tr.setSelection(selection).scrollIntoView())
}

const fixture = {
  selectText(value: string, offset: number) {
    let at: number | undefined
    view.state.doc.descendants((node, pos) => {
      if (node.isTextblock && node.textContent === value) at = pos + 1 + offset
      return at === undefined
    })
    if (at === undefined) throw new Error(`Text block not found: ${value}`)
    select(TextSelection.create(view.state.doc, at))
  },
  selectGap() {
    const secondRule = view.dom.querySelectorAll('hr')[1]
    const parent = secondRule.parentNode!
    const at = view.posAtDOM(parent, Array.from(parent.childNodes).indexOf(secondRule))
    select(new GapCursor(view.state.doc.resolve(at)))
  },
  selection() {
    const { selection, doc } = view.state
    return {
      type: selection.toJSON().type as string,
      anchorText: selection.$anchor.parent.textContent,
      headText: selection.$head.parent.textContent,
      headOffset: selection.$head.parentOffset,
      empty: selection.empty,
      unchanged: doc.eq(state.doc),
      history: undoDepth(view.state),
    }
  },
}
declare global { interface Window { editorTabFixture: typeof fixture } }
window.editorTabFixture = fixture
