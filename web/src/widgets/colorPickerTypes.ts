import type { ReactNode } from 'react'

export interface ColorPalette {
  name: string
  colors: readonly { label: string; color: string }[]
}

export interface ColorPickerProps {
  title: string
  value: string | null | 'mixed'
  palettes?: readonly ColorPalette[]
  preview: (candidate: string | null) => ReactNode
  onApply: (color: string | null) => void
  onClose: () => void
}
