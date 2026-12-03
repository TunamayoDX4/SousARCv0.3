import { redo, undo } from 'prosemirror-history'
import type { Node as PMNode } from 'prosemirror-model'
import type { Command, EditorState } from 'prosemirror-state'
import {
  inlineCommand, insertCode, insertTable, listCommand, markActive,
  paragraphCommand, quoteCommand, selectedTable, tableCommand,
} from './commands.ts'
import { schema } from './schema.ts'

type Pressed = (state: EditorState) => boolean
type ToolbarCommand =
  | { kind: 'command'; label: string; command: Command; pressed?: Pressed }
  | { kind: 'heading'; label: string }
  | { kind: 'link'; label: string; internal: boolean }

function button(label: string, command: Command, pressed?: Pressed): ToolbarCommand {
  return { kind: 'command', label, command, pressed }
}

function mark(label: string, name: Parameters<typeof inlineCommand>[0]) {
  return button(label, inlineCommand(name), state => markActive(state, name))
}

function listPressed(state: EditorState, ordered: boolean) {
  const { $from } = state.selection
  for (let depth = $from.depth; depth > 0; depth--) {
    const type = $from.node(depth).type
    if (type === schema.nodes.ordered_list) return ordered
    if (type === schema.nodes.bullet_list) return !ordered
  }
  return false
}

function tableButton(label: string, action: Parameters<typeof tableCommand>[0], pressed?: Pressed) {
  return button(label, tableCommand(action), pressed)
}

const isHeader = (cell: PMNode | null | undefined) => cell?.type === schema.nodes.table_header

export const toolbarCommands = {
  heading: { kind: 'heading', label: '見出し' },
  paragraph: button('段落', paragraphCommand),
  italic: mark('斜体', 'italic'),
  bold: mark('太字', 'strong'),
  small: mark('小字', 'small'),
  strike: mark('打ち消し線', 'strike'),
  emphasis: mark('傍点', 'emphasis'),
  'bullet-list': button('箇条書き', listCommand(false), state => listPressed(state, false)),
  'ordered-list': button('番号付きリスト', listCommand(true), state => listPressed(state, true)),
  quote: button('引用', quoteCommand, ({ selection: { $from } }) => {
    for (let depth = $from.depth; depth > 0; depth--) {
      if ($from.node(depth).type === schema.nodes.quote) return true
    }
    return false
  }),
  'external-link': { kind: 'link', label: '外部リンク', internal: false },
  'internal-link': { kind: 'link', label: '内部リンク', internal: true },
  'inline-code': mark('行内コード', 'code'),
  undo: button('取り消し', undo),
  redo: button('やり直し', redo),
  'insert-table': button('表を挿入', insertTable),
  'code-block': button('コードブロック', insertCode),
  'row-add': tableButton('行を追加', 'row-add'),
  'row-remove': tableButton('行を削除', 'row-remove'),
  'col-add': tableButton('列を追加', 'col-add'),
  'col-remove': tableButton('列を削除', 'col-remove'),
  'cell-header': tableButton('セルのヘッダー', 'cell-header', state => {
    const table = selectedTable(state)
    return !!table && isHeader(table.rows[table.row]?.maybeChild(table.col))
  }),
  'row-header': tableButton('行のヘッダー', 'row-header', state => {
    const table = selectedTable(state)
    const row = table?.rows[table.row]
    return !!row?.childCount && row.children.every(isHeader)
  }),
  'col-header': tableButton('列のヘッダー', 'col-header', state => {
    const table = selectedTable(state)
    if (!table) return false
    const cells = table.rows.flatMap(row => row.maybeChild(table.col) ?? [])
    return cells.length > 0 && cells.every(isHeader)
  }),
  caption: tableButton('表題を編集', 'caption'),
  'caption-remove': tableButton('表題を削除', 'caption-remove'),
} satisfies Record<string, ToolbarCommand>

export type ToolbarCommandId = keyof typeof toolbarCommands

export function isToolbarCommandId(value: unknown): value is ToolbarCommandId {
  return typeof value === 'string' && Object.hasOwn(toolbarCommands, value)
}
