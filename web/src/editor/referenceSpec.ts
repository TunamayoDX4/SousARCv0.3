import { validInlineReference } from '../functions/formulaSpec.ts'
import { validGridTarget } from '../references/gridTarget.ts'
import type { ExportTarget, Reference } from '../references/types.ts'

export { validInlineReference }

export function partialTarget(target: ExportTarget | undefined) {
  return target?.kind === 'row' || target?.kind === 'rect' || target?.kind === 'cell' || target?.kind === 'range'
}

export function clipboardReference(value: string | undefined) {
  if (!value) return false
  try {
    const ref = JSON.parse(value)
    return validInlineReference(ref) ? { ref } : false
  } catch {
    return false
  }
}

export function validBlockReference(ref: Reference) {
  if (ref.kind === 'retrieve') {
    const { target } = ref
    return ref.basis === undefined && ['heading', 'section', 'table', 'blocks', 'row', 'rect'].includes(target.kind) &&
      (!partialTarget(target) || validGridTarget(target))
  }
  if (ref.kind === 'snippet' && ref.target) {
    if (ref.query !== undefined || ref.depth !== undefined) return false
    if (ref.target.kind === 'heading') return ref.mode === 'headings' || ref.mode === 'sections'
    return (ref.mode === undefined || ref.mode === 'full') &&
      (ref.target.kind === 'table' || (ref.target.kind === 'row' && validGridTarget(ref.target)))
  }
  return true
}
