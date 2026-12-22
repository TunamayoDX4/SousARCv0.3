import { readAnchor } from '../reader/documentLink.ts'
import { validGridTarget } from '../references/gridTarget.ts'
import type { Endpoint, ExportTarget, InlineReferenceNode, RangeTarget, Reference } from '../references/types.ts'

export function partialTarget(target: ExportTarget | undefined) {
  return target?.kind === 'row' || target?.kind === 'rect' || target?.kind === 'cell' || target?.kind === 'range'
}

const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/

function validKey(key: unknown) {
  return typeof key === 'string' && !!readAnchor('#' + key)
}

function endpoint(point: Endpoint) {
  return !!point && Object.keys(point).length === 2 && validKey(point.key) &&
    Number.isInteger(point.offset) && point.offset >= 0 && point.offset <= 0xffffffff
}

function range({ parent, start, end }: RangeTarget) {
  return validKey(parent) && endpoint(start) && endpoint(end) && parent !== start.key && parent !== end.key &&
    (start.key !== end.key || start.offset < end.offset)
}

// Only the authored spec travels in rich clipboard HTML. Reject additional
// fields, including stale projections, and never accept an inline index/snippet.
export function validInlineReference(ref: Reference): ref is InlineReferenceNode['ref'] {
  if (!ref || typeof ref.document !== 'string' || !uuid.test(ref.document)) return false
  const size = Object.keys(ref).length
  if (ref.kind === 'import') return size === 3 && typeof ref.export_id === 'string' && uuid.test(ref.export_id)
  if (ref.kind !== 'retrieve') return false
  const { target, basis } = ref
  if (target?.kind === 'cell') return size === 3 && validGridTarget(target)
  return target?.kind === 'range' && size === 4 && Object.keys(target).length === 4 && range(target) &&
    typeof basis === 'string' && /^[0-9a-f]{64}$/.test(basis)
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
