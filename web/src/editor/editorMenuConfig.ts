import config from './editorMenu.json' with { type: 'json' }
import { toolbarCommands, type ToolbarCommand } from './toolbarCommands.ts'
import type { TableAxis } from './tableAxisActions.ts'
import type { MenuItem } from '../reader/contextMenuTypes.ts'

export type ClipboardOperation = 'copy' | 'cut' | 'paste' | 'paste-plain'
type ClipboardCommand = { operation: ClipboardOperation | 'insert'; axis?: TableAxis; placement?: 'after'; label: string }
type CellSelection = 'cell-range' | 'merged-cell'

const clipboardCommands = {
  copy: { operation: 'copy', label: 'コピー' },
  cut: { operation: 'cut', label: '切り取り' },
  paste: { operation: 'paste', label: '貼り付け' },
  'paste-plain': { operation: 'paste-plain', label: '書式なし貼り付け' },
  'row-insert': { operation: 'insert', axis: 'row', label: '空の行を挿入' },
  'row-add': { operation: 'insert', axis: 'row', placement: 'after', label: '空の行を追加' },
  'row-copy': { operation: 'copy', axis: 'row', label: '行をコピー' },
  'row-cut': { operation: 'cut', axis: 'row', label: '行を切り取り' },
  'row-paste': { operation: 'paste', axis: 'row', label: 'クリップボードの行を挿入' },
  'row-paste-after': { operation: 'paste', axis: 'row', placement: 'after', label: 'クリップボードの行を追加' },
  'column-insert': { operation: 'insert', axis: 'column', label: '空の列を挿入' },
  'column-add': { operation: 'insert', axis: 'column', placement: 'after', label: '空の列を追加' },
  'column-copy': { operation: 'copy', axis: 'column', label: '列をコピー' },
  'column-cut': { operation: 'cut', axis: 'column', label: '列を切り取り' },
  'column-paste': { operation: 'paste', axis: 'column', label: 'クリップボードの列を挿入' },
  'column-paste-after': { operation: 'paste', axis: 'column', placement: 'after', label: 'クリップボードの列を追加' },
} satisfies Record<string, ClipboardCommand>

const commands = {
  ...clipboardCommands,
  bold: toolbarCommands.bold, emphasis: toolbarCommands.emphasis, italic: toolbarCommands.italic,
  ruby: toolbarCommands.ruby, text_color: toolbarCommands.text_color, background_color: toolbarCommands.background_color,
  small: toolbarCommands.small, strike: toolbarCommands.strike,
  'cell-merge': { ...toolbarCommands['cell-merge'], label: 'セル結合' },
  'cell-split': { ...toolbarCommands['cell-split'], label: '結合の解除' },
}

interface MenuDefinition {
  id: string
  label?: string
  when?: 'cell'
  items: { id: string; command: keyof typeof commands; enabledWhen?: 'selection'; visibleWhen?: CellSelection }[]
}

export function validateEditorMenu(value: unknown): MenuDefinition[] {
  const seen = new Set<string>()
  function checkId(id: unknown): string {
    if (typeof id !== 'string' || !id || /\s/.test(id) || seen.has(id)) throw new Error(`Invalid editor menu id "${id}"`)
    seen.add(id)
    return id
  }
  if (!Array.isArray(value)) throw new Error('Expected editor menu sections')
  return value.map(section => {
    const id = checkId(section?.id)
    const { label, when, items } = section
    if (label !== undefined && (typeof label !== 'string' || !label.trim())) throw new Error(`Invalid label in ${id}`)
    if (when !== undefined && when !== 'cell') throw new Error(`Invalid condition in ${id}`)
    if (!Array.isArray(items)) throw new Error(`Expected editor menu items in ${id}`)
    return { id, label, when, items: items.map(item => {
      const id = checkId(item?.id)
      const { command, enabledWhen, visibleWhen } = item
      if (typeof command !== 'string' || !Object.hasOwn(commands, command)) throw new Error(`Unknown editor command in ${id}`)
      if (enabledWhen !== undefined && enabledWhen !== 'selection') throw new Error(`Invalid condition in ${id}`)
      if (visibleWhen !== undefined && visibleWhen !== 'cell-range' && visibleWhen !== 'merged-cell')
        throw new Error(`Invalid visibleWhen in ${id}`)
      return { id, command: command as keyof typeof commands, enabledWhen, visibleWhen }
    }) }
  })
}

const sections = validateEditorMenu(config)
export const formatItemIds = sections.flatMap(section => section.id === 'format' ? section.items.map(item => item.id) : [])

export const copyHeadingLinkId = 'copy-heading-link'

export function copyHeadingLinkItem(run: () => void): MenuItem {
  return { kind: 'action', id: copyHeadingLinkId, label: '見出しへのリンクをコピー', run }
}

export function editorMenuItems(scope: 'body' | 'cell', selection: boolean,
  bind: (command: ClipboardCommand | ToolbarCommand) => { disabled?: boolean; run: () => void },
  cellSelection?: CellSelection): MenuItem[] {
  const result: MenuItem[] = []
  for (const section of sections) {
    if ((section.when ?? 'body') !== scope) continue
    const visible = section.items.filter(item => !item.visibleWhen || item.visibleWhen === cellSelection)
    if (!visible.length) continue
    const items = visible.map(({ id, command, enabledWhen }): MenuItem => {
      const definition = commands[command]
      const action = bind(definition)
      return { id, kind: 'action', label: definition.label, run: action.run,
        disabled: action.disabled || (enabledWhen === 'selection' && !selection) }
    })
    if (section.label) result.push({ id: section.id, kind: 'submenu', label: section.label, items })
    else {
      if (result.length) result.push({ kind: 'separator' })
      result.push(...items)
    }
  }
  return result
}
