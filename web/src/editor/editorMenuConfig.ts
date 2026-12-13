import config from './editorMenu.json' with { type: 'json' }
import { toolbarCommands } from './toolbarCommands.ts'
import type { TableAxis } from './tableAxisActions.ts'
import type { MenuItem } from '../reader/contextMenuTypes.ts'

export type ClipboardOperation = 'copy' | 'cut' | 'paste' | 'paste-plain'
type ClipboardCommand = { operation: ClipboardOperation | 'insert'; axis?: TableAxis; label: string }

const clipboardCommands = {
  copy: { operation: 'copy', label: 'コピー' },
  cut: { operation: 'cut', label: '切り取り' },
  paste: { operation: 'paste', label: '貼り付け' },
  'paste-plain': { operation: 'paste-plain', label: '書式なし貼り付け' },
  'row-insert': { operation: 'insert', axis: 'row', label: '空の行を挿入' },
  'row-copy': { operation: 'copy', axis: 'row', label: '行をコピー' },
  'row-cut': { operation: 'cut', axis: 'row', label: '行を切り取り' },
  'row-paste': { operation: 'paste', axis: 'row', label: 'クリップボードの行を挿入' },
  'column-insert': { operation: 'insert', axis: 'column', label: '空の列を挿入' },
  'column-copy': { operation: 'copy', axis: 'column', label: '列をコピー' },
  'column-cut': { operation: 'cut', axis: 'column', label: '列を切り取り' },
  'column-paste': { operation: 'paste', axis: 'column', label: 'クリップボードの列を挿入' },
} satisfies Record<string, ClipboardCommand>

const commands = {
  ...clipboardCommands,
  bold: toolbarCommands.bold, emphasis: toolbarCommands.emphasis, italic: toolbarCommands.italic,
  small: toolbarCommands.small, strike: toolbarCommands.strike,
}

interface MenuDefinition {
  id: string
  label?: string
  when?: 'cell'
  items: { id: string; command: keyof typeof commands; enabledWhen?: 'selection' }[]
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
      const { command, enabledWhen } = item
      if (typeof command !== 'string' || !Object.hasOwn(commands, command)) throw new Error(`Unknown editor command in ${id}`)
      if (enabledWhen !== undefined && enabledWhen !== 'selection') throw new Error(`Invalid condition in ${id}`)
      return { id, command: command as keyof typeof commands, enabledWhen }
    }) }
  })
}

const sections = validateEditorMenu(config)
export const formatItemIds = sections.flatMap(section => section.id === 'format' ? section.items.map(item => item.id) : [])

export function editorMenuItems(scope: 'body' | 'cell', selection: boolean, bind: (command: ClipboardCommand | typeof toolbarCommands.bold) =>
  { disabled?: boolean; run: () => void }): MenuItem[] {
  const result: MenuItem[] = []
  for (const section of sections) {
    if ((section.when ?? 'body') !== scope) continue
    const items = section.items.map(({ id, command, enabledWhen }): MenuItem => {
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
