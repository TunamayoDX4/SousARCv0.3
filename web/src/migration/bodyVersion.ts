import type { EditableBody } from '../reader/types.ts'

export function writableVersion(version: unknown) {
  return version === 10 || version === 11 || version === 12 || version === 13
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
  if (writableVersion(body.schema_version)) return body
  if (body.schema_version !== 9) throw new RangeError('Unsupported SSDF version')
  return { ...body, schema_version: 10 }
}
