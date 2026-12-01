export type EmailLink = { flowId: string; token: string }
const tokenPattern = /^[A-Za-z0-9_-]{43}$/

export function takeEmailLink(
  location: Pick<Location, 'hash' | 'pathname' | 'search'>,
  history: Pick<History, 'state' | 'replaceState'>,
): EmailLink | 'invalid' | null {
  const params = new URLSearchParams(location.hash.slice(1))
  if (params.get('auth') !== 'email') return null
  history.replaceState(history.state, '', location.pathname + location.search)
  const flowId = params.get('flow_id') ?? ''
  const token = params.get('email_token') ?? ''
  if (!tokenPattern.test(flowId) || !tokenPattern.test(token)) return 'invalid'
  return { flowId, token }
}
