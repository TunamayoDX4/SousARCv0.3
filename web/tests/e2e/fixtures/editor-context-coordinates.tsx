import { useState } from 'react'
import { RichTextEditor } from '../../../src/editor/RichTextEditor'
import type { EditableBody, TableCell } from '../../../src/reader/types'
import '../../../src/theme.css'
import '../../../src/reader/document.css'

function cell(key: string, text = ''): TableCell<true> {
  return { type: 'table_cell', key, children: [{ type: 'paragraph', key: `${key}-paragraph`, children: text ? [{ type: 'text', key: `${key}-text`, text }] : [] }] }
}

const initialBody: EditableBody = {
  schema_version: 9,
  'doc-root': {
    type: 'section', anchor: 'root', heading: { level: 1, title: 'Context menu fixture' },
    children: [
      { type: 'paragraph', key: 'prose', children: [{ type: 'text', key: 'prose-text', text: 'Prose before the blocks' }] },
      {
        type: 'table', header: { metadata: { key: 'filled-table', display_name: 'Table caption' }, settings: { header_position: 'first_row' } },
        body: { rows: [1, 2, 3, 4].map(index => ({
          type: 'table_row', key: `row-${index}`,
          cols: ['A', 'B', 'C', 'D'].map(column => cell(column + index, column + index)),
        })) },
      },
      { type: 'code_block', key: 'filled-code', language: 'plaintext', text: 'alpha bravo' },
      { type: 'horizontal_rule', key: 'rule' },
      {
        type: 'table', header: { metadata: { key: 'empty-table' }, settings: {} },
        body: { rows: [{ type: 'table_row', key: 'empty-row', cols: [cell('empty-cell')] }] },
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
