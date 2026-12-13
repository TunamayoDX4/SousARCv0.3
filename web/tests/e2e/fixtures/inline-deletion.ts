import { TextSelection } from 'prosemirror-state'
import { EditorView } from 'prosemirror-view'
import { newKey } from '../../../src/editor/schema.ts'
import { createEditorState } from '../../../src/editor/state.ts'
import type { InlineNode } from '../../../src/reader/types.ts'

const children: InlineNode<true>[] = [{ type: 'text', key: newKey(), text: 'L' }]
const forward = location.search === '?forward'
const atom = forward || location.search === '?atom'
if (atom) children.push({ type: 'code', key: newKey(), text: '' }, { type: 'strong', key: newKey(), children: [] })

const state = createEditorState({ schema_version: 5, 'doc-root': {
  type: 'section', anchor: newKey(), heading: { level: 1, title: '' },
  children: [{ type: 'paragraph', key: newKey(), children }],
} })
const view = new EditorView(document.body, { state })
view.dispatch(state.tr.setSelection(TextSelection.create(state.doc, state.doc.content.size - (forward ? 4 : 2))))
view.focus()
