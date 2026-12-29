import { entryPath } from '../publicPath.ts'
import { readerRoutes } from './api.ts'
import { documentUrl, readAddress } from './documentAddress.ts'
import { documentLink, internalHref, readAnchor } from './documentLink.ts'
import type { BlockNode, DocumentBody, DocumentHeader } from './types.ts'
import { readResource } from './useResource.ts'

export type LinkSource =
  | { kind: 'address'; path: string; anchor: string | null }
  | NonNullable<ReturnType<typeof documentLink>>

export type ResolvedLink = { href: string; label: string }

export function parseLinkSource(text: string, origin: string): LinkSource | null {
  const link = documentLink(text)
  if (link?.kind !== 'external') return link
  const url = new URL(link.href)
  // URL.pathname would normalize a different path such as /other/../apps/arc/.
  // A pasted HTTPS origin can omit its root slash before the query.
  const literalPath = /^https?:\/\/[^/?#]+([^?#]*)/i.exec(link.href)?.[1]
  if (url.origin !== origin || (literalPath === '' ? '/' : literalPath) !== entryPath) return link
  const path = readAddress(url.search)
  if (path === null) return link
  const anchor = readAnchor(url.hash)
  if (!path || url.username || url.password || (url.hash && !anchor)) return null
  return { kind: 'address', path, anchor }
}

export function hasAnchor(body: DocumentBody<boolean> | null, anchor: string, kind?: 'section' | 'table'): boolean {
  function matches(node: BlockNode<boolean>): boolean {
    switch (node.type) {
      case 'section':
        return (kind !== 'table' && node.anchor === anchor) || node.children.some(matches)
      case 'table': return kind !== 'section' && node.header.metadata.key === anchor
      case 'quote': case 'collapse': case 'box': return node.children.some(matches)
      case 'list': return node.children.some(item => item.children.some(matches))
      default: return false
    }
  }
  return !!body && matches(body['doc-root'])
}

export async function resolveLink(source: LinkSource, signal: AbortSignal, read = readResource): Promise<ResolvedLink> {
  signal.throwIfAborted()
  if (source.kind === 'external') return { href: source.href, label: source.href }
  const route = source.kind === 'address' ? readerRoutes.resolveAddress(source.path) : readerRoutes.documentHeader(source.key)
  const { entry } = await read('documentHeader', route, signal)
  if (source.kind === 'document' && source.key !== entry.key) throw new Error('Unexpected document')
  const href = internalHref(entry.key, source.anchor)
  if (source.anchor) {
    const body = await read('document', readerRoutes.document(entry.key), signal)
    if (!hasAnchor(body, source.anchor)) throw new Error('Missing document anchor')
  }
  return { href, label: entry.title }
}

export async function copyDocumentLink(breadcrumbs: DocumentHeader['breadcrumbs'], anchor: string | null = null) {
  const url = documentUrl(breadcrumbs.map(crumb => crumb.segment).join('/'), location.origin, anchor)
  try {
    await navigator.clipboard.writeText(url)
    return { copied: true, url }
  } catch {
    return { copied: false, url }
  }
}
