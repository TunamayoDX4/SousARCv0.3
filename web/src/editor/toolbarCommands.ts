import type { BodyFunction } from './functionRegion.ts'
import type { ReferenceAction } from './referenceActions.ts'
import { redo, undo } from 'prosemirror-history'
import type { Command, EditorState } from 'prosemirror-state'
import {
  inlineCommand, insertCode, insertRule, insertTable, listCommand, markActive, mergeTableCells,
  paragraphCommand, quoteCommand, splitTableCell, tableCommand,
} from './commands.ts'
import type { Format } from './formatActions.ts'
import { restoreFunctionText } from './functionCells.ts'
import { schema } from './schema.ts'

type Pressed = (state: EditorState) => boolean
export type ToolbarCommand =
  | { kind: 'command'; label: string; command: Command; pressed?: Pressed; symbol?: string }
  | { kind: 'heading'; label: string }
  | { kind: 'header-position'; label: string }
  | { kind: 'format'; label: string; format: Format }
  | { kind: 'link'; label: string; internal: boolean }
  | { kind: 'image'; label: string }
  | { kind: 'reference'; label: string; action: ReferenceAction }
  | { kind: 'body-formula'; label: string; type: BodyFunction['type'] }
  | { kind: 'formula'; label: string; edit: boolean }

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

function tableButton(label: string, action: Parameters<typeof tableCommand>[0]) {
  return button(label, tableCommand(action))
}

export const toolbarCommands = {
  heading: { kind: 'heading', label: '見出し' },
  paragraph: button('段落', paragraphCommand),
  ruby: { kind: 'format', label: 'ルビ', format: 'ruby' },
  text_color: { kind: 'format', label: '文字色', format: 'text_color' },
  background_color: { kind: 'format', label: '背景色', format: 'background_color' },
  collapse: { kind: 'format', label: '折りたたみ', format: 'collapse' },
  box: { kind: 'format', label: '囲み枠', format: 'box' },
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
  undo: { kind: 'command', label: '取り消し', command: undo, symbol: '←' },
  redo: { kind: 'command', label: 'やり直し', command: redo, symbol: '→' },
  'insert-table': button('表を挿入', insertTable),
  'code-block': button('コードブロック', insertCode),
  'horizontal-rule': button('水平線', insertRule),
  image: { kind: 'image', label: '画像' },
  'reference-export': { kind: 'reference', label: '輸出', action: 'export' },
  'reference-exports': { kind: 'reference', label: '輸出一覧', action: 'exports' },
  'reference-usages': { kind: 'reference', label: '参照元', action: 'usages' },
  'reference-import': { kind: 'reference', label: '輸入', action: 'import' },
  'reference-retrieve': { kind: 'reference', label: '取寄', action: 'retrieve' },
  'reference-index': { kind: 'reference', label: '目次', action: 'index' },
  'reference-snippet': { kind: 'reference', label: 'スニペット', action: 'snippet' },
  'reference-open': { kind: 'reference', label: '元を開く', action: 'open' },
  'reference-refresh': { kind: 'reference', label: '再取得', action: 'refresh' },
  'reference-edit': { kind: 'reference', label: '変更', action: 'edit' },
  'reference-remove': { kind: 'reference', label: '解除', action: 'remove' },
  'inline-function': { kind: 'body-formula', label: 'インライン関数を挿入', type: 'inline_function' },
  'block-function': { kind: 'body-formula', label: 'ブロック関数を挿入', type: 'block_function' },
  'formula-insert': { kind: 'formula', label: '関数セルに切り替え', edit: false },
  'formula-edit': { kind: 'formula', label: '式を編集', edit: true },
  'formula-restore': button('通常セルに戻す', restoreFunctionText),
  'row-add': tableButton('行を追加', 'row-add'),
  'row-remove': tableButton('行を削除', 'row-remove'),
  'col-add': tableButton('列を追加', 'col-add'),
  'col-remove': tableButton('列を削除', 'col-remove'),
  'header-position': { kind: 'header-position', label: 'ヘッダの位置' },
  'cell-merge': button('セルを結合', mergeTableCells),
  'cell-split': button('結合を解除', splitTableCell),
  caption: tableButton('表題を編集', 'caption'),
  'caption-remove': tableButton('表題を削除', 'caption-remove'),
} satisfies Record<string, ToolbarCommand>

export type ToolbarCommandId = keyof typeof toolbarCommands

export function isToolbarCommandId(value: unknown): value is ToolbarCommandId {
  return typeof value === 'string' && Object.hasOwn(toolbarCommands, value)
}
