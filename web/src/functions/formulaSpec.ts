import { readAnchor } from '../reader/documentLink.ts'
import type { CellFormula } from '../reader/types.ts'
import { validGridTarget } from '../references/gridTarget.ts'
import type { Endpoint, InlineReferenceNode, RangeTarget, Reference } from '../references/types.ts'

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

// A formula may also select a whole block, but cannot store an index,
// snippet, projection or direct result key. Rust validates expression syntax.
function validInput(ref: Reference) {
  if (ref?.kind !== 'retrieve' || ref.target?.kind === 'cell' || ref.target?.kind === 'range') return validInlineReference(ref)
  if (typeof ref.document !== 'string' || !uuid.test(ref.document) ||
      Object.keys(ref).length !== 3) return false
  const { target } = ref
  switch (target?.kind) {
    case 'heading': case 'section': case 'table':
      return Object.keys(target).length === 2 && validKey(target.key)
    case 'blocks':
      return Object.keys(target).length === 3 && validKey(target.parent) && Array.isArray(target.keys) &&
        target.keys.length > 0 && target.keys.length <= 128 && target.keys.every(validKey) &&
        new Set([target.parent, ...target.keys]).size === target.keys.length + 1
    case 'row': case 'rect': return validGridTarget(target)
    default: return false
  }
}

export function validFormula(formula: CellFormula) {
  return [1, 2, 3, 4].includes(formula?.language_version) && typeof formula.source === 'string' &&
    !!formula.source.trim() && Object.keys(formula).every(key => ['language_version', 'source', 'input'].includes(key)) &&
    (!('input' in formula) || (formula.language_version === 4 && !!formula.input && validInput(formula.input)))
}
