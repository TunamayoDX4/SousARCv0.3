import type { BoxKind } from '../reader/types.ts'

export type ColorName = 'text_color' | 'background_color'
export type FrameOptions =
  | { type: 'collapse'; title: string | null; default_close: boolean }
  | { type: 'box'; title: string | null; kind: BoxKind }

export function validLabel(value: string) {
  return !!value.trim() && !/[\p{Cc}\u2028\u2029]/u.test(value)
}
