import config from './toolbarTabs.json' with { type: 'json' }
import { isToolbarCommandId, type ToolbarCommandId } from './toolbarCommands.ts'

export interface ToolbarTab {
  readonly id: string
  readonly label: string
  readonly when?: 'table'
  readonly commands: readonly ToolbarCommandId[]
}

export function validateToolbarTabs(config: unknown): ToolbarTab[] {
  if (!Array.isArray(config)) throw new Error('toolbarTabs.json must contain an array of tabs')

  const tabs: unknown[] = config
  const seen = new Set<string>()
  return tabs.map((tab, index) => {
    const { id, label, when, commands } = (tab ?? {}) as Record<string, unknown>
    if (typeof id !== 'string' || !id || /\s/.test(id)) {
      throw new Error(`Invalid toolbar tab ID at index ${index}`)
    }
    if (seen.has(id)) throw new Error(`Duplicate toolbar tab ID "${id}"`)
    seen.add(id)
    if (typeof label !== 'string' || !label.trim()) throw new Error(`Invalid label for toolbar tab "${id}"`)
    if (when !== undefined && when !== 'table') throw new Error(`Invalid condition for toolbar tab "${id}"`)
    if (!Array.isArray(commands)) throw new Error(`Invalid commands for toolbar tab "${id}"`)
    const commandIds = commands.map((command: unknown) => {
      if (!isToolbarCommandId(command)) throw new Error(`Unknown toolbar command "${String(command)}" in tab "${id}"`)
      return command
    })
    return { id, label, when, commands: commandIds }
  })
}

export const toolbarTabs = validateToolbarTabs(config)
const initialTab = toolbarTabs.find(tab => tab.id === 'basic' && !tab.when)
if (!initialTab) throw new Error('toolbarTabs.json requires an always-enabled basic tab')
export const basicTab = initialTab
