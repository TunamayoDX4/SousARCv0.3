import type { ColorPalette } from './colorPickerTypes.ts'

export const standardColorPalette: ColorPalette = {
  name: '標準色',
  colors: [
    { label: '水色', color: '#93c5fd' },
    { label: '薄緑', color: '#86efac' },
    { label: '薄黄', color: '#fef08a' },
    { label: '薄橙', color: '#fdba74' },
    { label: '薄赤', color: '#fca5a5' },
    { label: '薄紫', color: '#d8b4fe' },
    { label: '薄茶', color: '#d6b89c' },
    { label: '白', color: '#ffffff' },
    { label: '青', color: '#2563eb' },
    { label: '緑', color: '#16a34a' },
    { label: '黄', color: '#eab308' },
    { label: '橙', color: '#ea580c' },
    { label: '赤', color: '#dc2626' },
    { label: '紫', color: '#9333ea' },
    { label: '茶', color: '#8b5e3c' },
    { label: '灰', color: '#737373' },
    { label: '濃青', color: '#1e40af' },
    { label: '濃緑', color: '#166534' },
    { label: '濃黄', color: '#854d0e' },
    { label: '濃橙', color: '#9a3412' },
    { label: '濃赤', color: '#991b1b' },
    { label: '濃紫', color: '#581c87' },
    { label: '濃茶', color: '#5c4033' },
    { label: '黒', color: '#000000' },
  ],
}

// null is an explicit removal. Undefined means there is no candidate to apply.
export function colorCandidate(draft: string | null | undefined): string | null | undefined {
  if (draft == null) return draft
  const hex = draft.trim().replace(/^#/, '').toLowerCase()
  if (/^[0-9a-f]{3}$/.test(hex)) return `#${[...hex].map(digit => digit.repeat(2)).join('')}`
  return /^[0-9a-f]{6}$/.test(hex) ? `#${hex}` : undefined
}
