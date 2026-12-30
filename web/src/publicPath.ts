function validPublicPath(path: string) {
  if (path === '') return true
  const segments = path.slice(1).split('/')
  return (
    path.startsWith('/') &&
    segments[0] !== '.well-known' &&
    segments.every(part => /^[A-Za-z0-9._~-]+$/.test(part) && part !== '.' && part !== '..')
  )
}

// Content redirects the entry to P/ before serving the same HTML at every mount.
export function publicPathFromEntry(pathname: string): string {
  const path = pathname.slice(0, -1)
  if (!pathname.endsWith('/') || !validPublicPath(path)) throw new Error('Invalid SousARC entry path')
  return path
}

// Only a directory served in a window is an app entry. Standalone development
// pages use the root API. Workers receive P explicitly from the window.
const pathname = globalThis.window?.location?.pathname
export const publicPath = pathname?.endsWith('/') ? publicPathFromEntry(pathname) : ''
export const entryPath = publicPath + '/'

/** Accept only application routes, with any path segments and query already encoded. */
export function apiPath(route: string, prefix = publicPath): string {
  const [path] = route.split('?', 1)
  if (
    !validPublicPath(prefix) ||
    !path.startsWith('/') ||
    path.includes('//') ||
    /[\\#\s\p{Cc}]/u.test(route) ||
    /\/(?:\.|%2e){1,2}(?:\/|$)/i.test(path)
  ) {
    throw new Error('Invalid SousARC API route')
  }
  return prefix + '/api/v1' + route
}

export function storageName(name: string): string {
  return publicPath ? publicPath + ':' + name : name
}
