const internal = /^sarcdoc:([0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12})(?:#([A-Za-z0-9_-]{10}[AEIMQUYcgkosw048]))?$/

export function documentLink(href: string) {
  const match = internal.exec(href)
  if (match && match[0] === href) return { kind: 'document', key: match[1], anchor: match[2] ?? null } as const
  if (!/^https?:\/\//i.test(href) || /[\s\\\x00-\x1f\x7f]/.test(href)) return null
  try {
    if (new URL(href).hostname) return { kind: 'external', href } as const
  } catch { /* URL に変換できないリンクもラベルは表示する。 */ }
  return null
}
