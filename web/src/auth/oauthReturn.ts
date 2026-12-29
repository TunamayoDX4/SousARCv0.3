import { publicPath } from '../publicPath.ts'

export function oauthReturn(search: string): string | null {
  const values = new URLSearchParams(search).getAll('oauth_return')
  if (values.length !== 1) return null
  const [value] = values
  if (/[#\\\s\p{Cc}]/u.test(value)) return null
  const authorize = publicPath + '/oauth/authorize?'
  return value.startsWith(authorize) && value.length > authorize.length ? value : null
}
