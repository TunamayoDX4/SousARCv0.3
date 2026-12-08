import config from './toolbarTabs.json' with { type: 'json' }
import { isToolbarCommandId, type ToolbarCommandId } from './toolbarCommands.ts'

type CommandKeys = Partial<Record<ToolbarCommandId, readonly string[]>>

export interface ToolbarGroup {
  readonly label: string
  readonly commands: readonly ToolbarCommandId[]
  readonly keys?: readonly string[]
  readonly commandKeys?: CommandKeys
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

function validateKeys(value: unknown, used: Set<string>, location: string): string[] {
  if (!Array.isArray(value) || !value.length) throw new Error(`Invalid toolbar keytips in ${location}`)
  return value.map(key => {
    if (typeof key !== 'string' || !/^[a-z0-9]$/i.test(key)) {
      throw new Error(`Invalid toolbar keytip "${String(key)}" in ${location}`)
    }
    const normalized = key.toLowerCase()
    if (used.has(normalized)) throw new Error(`Duplicate toolbar keytip "${normalized}" in ${location}`)
    used.add(normalized)
    return normalized
  })
}

function validateCommandKeys(value: unknown, commands: readonly ToolbarCommandId[], location: string): CommandKeys {
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    throw new Error(`Invalid command keytips in ${location}`)
  }
  const used = new Set<string>()
  const result: CommandKeys = {}
  for (const [id, keys] of Object.entries(value)) {
    if (!isToolbarCommandId(id) || !commands.includes(id)) {
      throw new Error(`Keytip for unlisted toolbar command "${id}" in ${location}`)
    }
    if (commands.indexOf(id) !== commands.lastIndexOf(id)) {
      throw new Error(`Duplicate toolbar keytip for repeated command "${id}" in ${location}`)
    }
    result[id] = validateKeys(keys, used, `${location}, command "${id}"`)
  }
  return result
}

function validateGroup(label: string, commands: unknown, commandKeys: unknown, location: string): ToolbarGroup {
  const ids = validateCommands(commands, location)
  return {
    label, commands: ids,
    ...(commandKeys === undefined ? {} : { commandKeys: validateCommandKeys(commandKeys, ids, location) }),
  }
}

function validateGroups(value: unknown, tabId: string): ToolbarGroup[] {
  if (!Array.isArray(value)) throw new Error(`Invalid groups in tab "${tabId}"`)
  const used = new Set<string>()
  return value.map((group, index) => {
    const { label, commands, keys, commandKeys } = (group ?? {}) as Record<string, unknown>
    if (typeof label !== 'string' || !label.trim()) throw new Error(`Invalid group label in tab "${tabId}" at index ${index}`)
    const location = `tab "${tabId}", group "${label}"`
    return {
      ...validateGroup(label, commands, commandKeys, location),
      ...(keys === undefined ? {} : { keys: validateKeys(keys, used, location) }),
    }
  })
}

export function validateToolbarTabs(config: unknown): ToolbarTab[] {
  if (!Array.isArray(config)) throw new Error('toolbarTabs.json must contain an array of tabs')

  const tabs: unknown[] = config
  const seen = new Set<string>()
  const usedKeys = new Set<string>()
  let hasDocumentPanel = false
  const validated = tabs.map((tab, index): ToolbarTab => {
    const { id, label, when, panel, commands, groups, keys, commandKeys } = (tab ?? {}) as Record<string, unknown>
    if (typeof id !== 'string' || !id || /\s/.test(id)) {
      throw new Error(`Invalid toolbar tab ID at index ${index}`)
    }
    if (seen.has(id)) throw new Error(`Duplicate toolbar tab ID "${id}"`)
    seen.add(id)
    if (typeof label !== 'string' || !label.trim()) throw new Error(`Invalid label for toolbar tab "${id}"`)
    if (when !== undefined && when !== 'table') throw new Error(`Invalid condition for toolbar tab "${id}"`)
    const location = `tab "${id}"`
    const shortcuts = keys === undefined ? {} : { keys: validateKeys(keys, usedKeys, location) }
    if (panel !== undefined) {
      if (panel !== 'document' || hasDocumentPanel || id === 'basic' || when || groups !== undefined ||
        commandKeys !== undefined || !Array.isArray(commands) || commands.length) {
        throw new Error('Invalid document settings panel')
      }
      hasDocumentPanel = true
      return { id, label, panel, commands: [], ...shortcuts }
    }
    if (groups !== undefined) {
      if (commandKeys !== undefined) throw new Error(`Specify command keytips in groups in ${location}`)
      const validatedGroups = validateGroups(groups, id)
      const ordered = validatedGroups.flatMap(group => group.commands)
      if (commands !== undefined && (!Array.isArray(commands) || commands.length !== ordered.length ||
        commands.some((command, i) => command !== ordered[i]))) {
        throw new Error(`Conflicting commands and groups in tab "${id}"`)
      }
      return { id, label, when, groups: validatedGroups, commands: ordered, ...shortcuts }
    }
    return { id, when, ...validateGroup(label, commands, commandKeys, location), ...shortcuts }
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
