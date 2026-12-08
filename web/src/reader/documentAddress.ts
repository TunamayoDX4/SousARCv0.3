const readParameter = 'read'

export function readAddress(search: string): string | null {
  const paths = new URLSearchParams(search).getAll(readParameter)
  return paths.length === 0 ? null : paths.length === 1 ? paths[0] : ''
}

export function documentUrl(path: string, origin: string): string {
  const url = new URL('/', origin)
  url.searchParams.set(readParameter, path)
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
  url.searchParams.delete(readParameter)
  history.replaceState(history.state, '', url)
}
