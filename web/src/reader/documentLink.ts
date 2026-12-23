const internal = /^sarcdoc:([0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12})(#.*)?$/

// A link in imported text has a return point too, but still targets a section or table.
export type ReferenceNavigation =
  | { returnTo: string; target?: 'source' }
  | { target: 'insertion'; returnTo?: never }

export type OpenDocumentLink = (key: string, anchor: string | null, navigation?: ReferenceNavigation) => void

// SSDF anchors encode eight bytes as unpadded base64url, with two zero bits at the end.
export function readAnchor(hash: string): string | null {
  return /^#[A-Za-z0-9_-]{10}[AEIMQUYcgkosw048]$/.test(hash) ? hash.slice(1) : null
}

export function documentLink(href: string) {
  const match = internal.exec(href)
  if (match) {
    const anchor = readAnchor(match[2] ?? '')
    if (match[2] && !anchor) return null
    return { kind: 'document', key: match[1], anchor } as const
  }
  if (!/^https?:\/\//i.test(href) || /[\s\\\p{Cc}]/u.test(href)) return null
  try {
    if (new URL(href).hostname) return { kind: 'external', href } as const
  } catch { /* URL に変換できないリンクもラベルは表示する。 */ }
  return null
}

export function internalHref(key: string, anchor: string | null) {
  const href = 'sarcdoc:' + key + (anchor === null ? '' : '#' + anchor)
  const link = documentLink(href)
  if (link?.kind !== 'document' || link.key !== key) throw new Error('Invalid document link')
  return href
}
