import { undoDepth } from 'prosemirror-history'
import { EditorView } from 'prosemirror-view'
import { codeBlockView } from '../../../src/editor/codeBlock.ts'
import { newKey } from '../../../src/editor/schema.ts'
import { createEditorState } from '../../../src/editor/state.ts'
import type { BlockNode } from '../../../src/reader/types.ts'
import 'prosemirror-view/style/prosemirror.css'
import 'prosemirror-gapcursor/style/gapcursor.css'
import '../../../src/reader/document.css'
import '../../../src/editor/editor.css'
import '../../../src/editor/codeBlock.css'
import '../../../src/editor/richtext.css'
import '../../../src/editor/tableHover.css'

type Block = BlockNode<true>
const text = (text: string) => ({ type: 'text' as const, text, key: newKey() })
const p = (value: string): Block => ({ type: 'paragraph', key: newKey(), children: [text(value)] })
const code = (text = ''): Block => ({ type: 'code_block', key: newKey(), language: 'plaintext', text })
const rule = (): Block => ({ type: 'horizontal_rule', key: newKey() })
const quote = (...children: Block[]): Block => ({ type: 'quote', key: newKey(), children })
const list = (ordered: boolean, ...items: Block[][]): Block => ({
  type: 'list', key: newKey(), ordered, children: items.map(children => ({ type: 'list_item', key: newKey(), children })),
})
const table = (value?: string): Block => ({
  type: 'table', header_position: 'none', anchor: newKey(), children: value === undefined ? [] :
    [{ type: 'table_row', key: newKey(), children: [{ type: 'table_cell', key: newKey(), children: [text(value)] }] }],
})
const examples: Record<string, Block[]> = {
  blocks: [code(), code('code'), table(), table('cell'), quote(), quote(p('quote')), rule(),
    list(false), list(false, [p('bullet')]), list(true), list(true, [p('ordered')])],
  nested: [quote(code(), table('cell'), list(true, [rule(), list(false, [code('last')])]), p('inside')), p('next')],
  mixed: [rule(), list(false,
    [code('lead')],
    [p('first'), list(true, [p('middle')], [p('last'), code('tail')])],
    [table('cell')],
  ), p('next')],
  prose: [p('one'), p('two')],
  arrows: [p('start'), code('code'), p('end')],
  input: [code('left'), code('right')],
  frames: [
    { type: 'box', key: newKey(), kind: 'important', children: [code('inside'), rule()] },
    { type: 'collapse', key: newKey(), default_close: true, children: [p('last')] },
  ],
  paragraph: [p('last')],
  heading: [{ type: 'section', anchor: newKey(), heading: { level: 2, title: 'Heading' }, children: [] }],
  title: [],
}
const state = createEditorState({
  schema_version: location.search === '?frames' ? 7 : 6,
  'doc-root': { type: 'section', heading: { level: 1, title: 'Title' }, anchor: newKey(), children: examples[location.search.slice(1)] },
})
const view = new EditorView(document.querySelector('.richtext-stage'), {
  state, nodeViews: { code_block: codeBlockView }, attributes: { class: 'reader-content richtext-body' },
})

export function cursor() {
  const { selection, doc } = view.state
  const { $from } = selection
  return {
    type: selection.toJSON().type, parent: $from.parent.type.name, index: $from.index(),
    before: $from.nodeBefore?.type.name, offset: $from.parentOffset, empty: selection.empty,
    anchor: selection.anchor, head: selection.head, text: $from.parent.textContent,
    unchanged: doc.eq(state.doc), history: undoDepth(view.state),
  }
}
declare global { interface Window { cursor: typeof cursor } }
window.cursor = cursor
