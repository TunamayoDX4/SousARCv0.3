import config from './toolbarTabs.json' with { type: 'json' }
import { isToolbarCommandId, type ToolbarCommandId } from './toolbarCommands.ts'

export interface ToolbarGroup {
  readonly label: string
  readonly commands: readonly ToolbarCommandId[]
}

export interface ToolbarTab extends ToolbarGroup {
  readonly id: string
  readonly when?: 'table'
  readonly panel?: 'document'
  readonly groups?: readonly ToolbarGroup[]
}

function validateCommands(commands: unknown, location: string): ToolbarCommandId[] {
  if (!Array.isArray(commands)) throw new Error(`Invalid commands in ${location}`)
  // Older custom ribbons could contain any combination of the three header toggles.
  let hasHeaderPosition = commands.includes('header-position')
  const ids: ToolbarCommandId[] = []
  for (const command of commands) {
    if (command === 'cell-header' || command === 'row-header' || command === 'col-header') {
      if (!hasHeaderPosition) ids.push('header-position')
      hasHeaderPosition = true
      continue
    }
    if (!isToolbarCommandId(command)) throw new Error(`Unknown toolbar command "${String(command)}" in ${location}`)
    ids.push(command)
  }
  return ids
}

function validateGroups(value: unknown, tabId: string): ToolbarGroup[] {
  if (!Array.isArray(value)) throw new Error(`Invalid groups in tab "${tabId}"`)
  return value.map((group, index) => {
    const { label, commands } = (group ?? {}) as Record<string, unknown>
    if (typeof label !== 'string' || !label.trim()) throw new Error(`Invalid group label in tab "${tabId}" at index ${index}`)
    return { label, commands: validateCommands(commands, `tab "${tabId}", group "${label}"`) }
  })
}

export function validateToolbarTabs(config: unknown): ToolbarTab[] {
  if (!Array.isArray(config)) throw new Error('toolbarTabs.json must contain an array of tabs')

  const tabs: unknown[] = config
  const seen = new Set<string>()
  let hasDocumentPanel = false
  const validated = tabs.map((tab, index): ToolbarTab => {
    const { id, label, when, panel, commands, groups } = (tab ?? {}) as Record<string, unknown>
    if (typeof id !== 'string' || !id || /\s/.test(id)) {
      throw new Error(`Invalid toolbar tab ID at index ${index}`)
    }
    if (seen.has(id)) throw new Error(`Duplicate toolbar tab ID "${id}"`)
    seen.add(id)
    if (typeof label !== 'string' || !label.trim()) throw new Error(`Invalid label for toolbar tab "${id}"`)
    if (when !== undefined && when !== 'table') throw new Error(`Invalid condition for toolbar tab "${id}"`)
    if (panel !== undefined) {
      if (panel !== 'document' || hasDocumentPanel || id === 'basic' || when || groups !== undefined || !Array.isArray(commands) || commands.length) {
        throw new Error('Invalid document settings panel')
      }
      hasDocumentPanel = true
      return { id, label, panel, commands: [] }
    }
    if (groups !== undefined) {
      const validatedGroups = validateGroups(groups, id)
      const ordered = validatedGroups.flatMap(group => group.commands)
      if (commands !== undefined && (!Array.isArray(commands) || commands.length !== ordered.length ||
        commands.some((command, i) => command !== ordered[i]))) {
        throw new Error(`Conflicting commands and groups in tab "${id}"`)
      }
      return { id, label, when, groups: validatedGroups, commands: ordered }
    }
    return { id, label, when, commands: validateCommands(commands, `tab "${id}"`) }
  })
  if (!hasDocumentPanel) {
    let id = 'document'
    while (seen.has(id)) id += '-settings'
    validated.unshift({ id, label: '文書', panel: 'document', commands: [] })
  }
  return validated
}

export function validateToolbarConfig(config: unknown): { tabs: ToolbarTab[]; operations: ToolbarGroup } {
  if (Array.isArray(config)) {
    return { tabs: validateToolbarTabs(config), operations: { label: '操作', commands: [] } }
  }
  const { tabs, operations } = (config ?? {}) as Record<string, unknown>
  const { label, commands } = (operations ?? {}) as Record<string, unknown>
  if (typeof label !== 'string' || !label.trim()) throw new Error('Invalid label for toolbar operations')
  return { tabs: validateToolbarTabs(tabs), operations: { label, commands: validateCommands(commands, 'operations') } }
}

export const { tabs: toolbarTabs, operations: toolbarOperations } = validateToolbarConfig(config)
const initialTab = toolbarTabs.find(tab => tab.id === 'basic' && !tab.when)
if (!initialTab) throw new Error('toolbarTabs.json requires an always-enabled basic tab')
export const basicTab = initialTab
