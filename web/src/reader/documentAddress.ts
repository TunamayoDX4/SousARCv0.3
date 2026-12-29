import { entryPath } from '../publicPath.ts'
import { readAnchor } from './documentLink.ts'

const readParameter = 'read'

export function readAddress(search: string): string | null {
  const paths = new URLSearchParams(search).getAll(readParameter)
  return paths.length === 0 ? null : paths.length === 1 ? paths[0] : ''
}

export function readDocumentAddress(search: string, hash: string) {
  const path = readAddress(search)
  return path === null ? null : { path, anchor: path ? readAnchor(hash) : null }
}

export function documentUrl(path: string, origin: string, anchor: string | null = null): string {
  const url = new URL(entryPath, origin)
  url.searchParams.set(readParameter, path)
  if (anchor !== null) {
    if (!readAnchor('#' + anchor)) throw new Error('Invalid document anchor')
    url.hash = anchor
  }
  return url.href
}

export function updateReadAddress(path: string) {
  const url = new URL(location.href)
  if (!url.searchParams.has(readParameter) || url.searchParams.get(readParameter) === path) return
  url.searchParams.set(readParameter, path)
  history.replaceState(history.state, '', url)
}

export function clearReadAddress() {
  const url = new URL(location.href)
  if (!url.searchParams.has(readParameter)) return
  if (readAnchor(url.hash)) url.hash = ''
  url.searchParams.delete(readParameter)
  history.replaceState(history.state, '', url)
}
