import type { Entry, Tree } from '../reader/types.ts'

export interface LinkPickerContext {
  entry: Entry
  tree?: Tree
}

export interface LinkSearchProps {
  context?: LinkPickerContext
  hidden: boolean
  excludeKey?: string
  onSelect: (entry: Entry) => void
}

export interface LinkOutlineProps {
  entry: Entry
  pending: boolean
  onBack: () => void
  onSelect: (anchor: string | null) => void
}
