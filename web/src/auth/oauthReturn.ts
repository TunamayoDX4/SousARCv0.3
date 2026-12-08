export function oauthReturn(search: string): string | null {
  const values = new URLSearchParams(search).getAll('oauth_return')
  if (values.length !== 1) return null
  const [value] = values
  if (value.includes('#') || /[\u0000-\u001F\u007F]/.test(value)) return null
  const pathname = value.split('?', 1)[0]
  return pathname === '/oauth/authorize' ? value : null
}
