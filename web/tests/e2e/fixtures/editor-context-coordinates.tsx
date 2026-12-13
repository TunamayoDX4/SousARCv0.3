import { useState } from 'react'
import { RichTextEditor } from '../../../src/editor/RichTextEditor'
import type { EditableBody, TableCell } from '../../../src/reader/types'
import '../../../src/theme.css'
import '../../../src/reader/document.css'

function cell(key: string, text = ''): TableCell<true> {
  return { type: 'table_cell', key, children: text ? [{ type: 'text', key: `${key}-text`, text }] : [] }
}

const initialBody: EditableBody = {
  schema_version: 6,
  'doc-root': {
    type: 'section', anchor: 'root', heading: { level: 1, title: 'Context menu fixture' },
    children: [
      { type: 'paragraph', key: 'prose', children: [{ type: 'text', key: 'prose-text', text: 'Prose before the blocks' }] },
      {
        type: 'table', anchor: 'filled-table', caption: 'Table caption', header_position: 'first_row',
        children: [
          { type: 'table_row', key: 'head', children: [cell('head-one', 'Header one'), cell('head-two', 'Header two')] },
          { type: 'table_row', key: 'row', children: [cell('body-one', 'Cell one'), cell('body-two', 'Cell two')] },
        ],
      },
      { type: 'code_block', key: 'filled-code', language: 'plaintext', text: 'alpha bravo' },
      { type: 'horizontal_rule', key: 'rule' },
      {
        type: 'table', anchor: 'empty-table', header_position: 'none',
        children: [{ type: 'table_row', key: 'empty-row', children: [cell('empty-cell')] }],
      },
      { type: 'code_block', key: 'empty-code', language: 'plaintext', text: '' },
      { type: 'paragraph', key: 'tail', children: [{ type: 'text', key: 'tail-text', text: 'Prose after the blocks' }] },
    ],
  },
}

export default function FixtureApp() {
  const [body, setBody] = useState(initialBody)
  return <main style={{ maxWidth: 720, margin: '24px auto' }}>
    <RichTextEditor sessionId="context-coordinates" title="Context menu fixture" initialBody={initialBody}
      onChange={setBody} onAddBody={() => {}}>{null}</RichTextEditor>
    <output data-testid="body" hidden>{JSON.stringify(body)}</output>
  </main>
}
