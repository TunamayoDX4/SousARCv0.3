import type { EditableBody } from '../reader/types.ts'

export function writableVersion(version: unknown) {
  return version === 10 || version === 11
}

// Keep ordinary writes on v10 until references are used.
export function currentBody(body: EditableBody): EditableBody {
  if (writableVersion(body.schema_version)) return body
  if (body.schema_version !== 9) throw new RangeError('Unsupported SSDF version')
  return { ...body, schema_version: 10 }
}
