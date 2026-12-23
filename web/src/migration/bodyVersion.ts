import type { EditableBody } from '../reader/types.ts'

export function writableVersion(version: unknown) {
  return version === 10 || version === 11 || version === 12 || version === 13 || version === 14 || version === 15
}

// Unknown requests must stay on disk. Only the old 1–9 formats may be
// reconciled via their receipts and reissued with a fresh request ID.
export function legacyRequest(version: unknown) {
  if (writableVersion(version)) return false
  if (typeof version === 'number' && Number.isInteger(version) && version >= 1 && version <= 9) return true
  throw new RangeError('Unsupported SSDF version')
}

// Keep ordinary writes on v10 unless the document needs a later version.
export function currentBody(body: EditableBody): EditableBody {
  if (body.schema_version !== 9 && !writableVersion(body.schema_version)) throw new RangeError('Unsupported SSDF version')
  if (body.schema_version >= 14) return body
  // History entries may inherit definitions added after the original edit.
  const exports = body.metadata?.exports
  if (exports?.some(({ target }) => target.kind === 'result')) return { ...body, schema_version: 14 }
  if (body.schema_version === 13) return body
  if (exports?.some(({ target }) =>
    target.kind === 'row' || target.kind === 'rect' || target.kind === 'cell' || target.kind === 'range')) {
    return { ...body, schema_version: 13 }
  }
  const minimum = exports ? 11 : 10
  return body.schema_version >= minimum ? body : { ...body, schema_version: minimum }
}
