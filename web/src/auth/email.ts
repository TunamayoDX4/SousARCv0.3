export type EmailFlow =
  | { step: 'register-email' | 'register-credential' | 'replace-credential'; id: string }
  | { step: 'recovery-email' | 'recovery-verify'; id: string; hint: string }

export type EmailLink = { flowId: string; token: string }
const storageKey = 'sousarc.auth.flow'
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

export function readEmailFlow(): EmailFlow | null {
  try {
    const flow = JSON.parse(localStorage.getItem(storageKey) ?? 'null')
    if (!flow || typeof flow.id !== 'string' || !tokenPattern.test(flow.id)) return null
    switch (flow.step) {
      case 'register-email':
      case 'register-credential':
      case 'replace-credential':
        return { step: flow.step, id: flow.id }
      case 'recovery-email':
      case 'recovery-verify':
        if (typeof flow.hint === 'string') return { step: flow.step, id: flow.id, hint: flow.hint }
    }
  } catch {
    // The current tab can still continue in memory if browser storage is blocked.
  }
  return null
}

export function storeEmailFlow(flow: EmailFlow | null) {
  try {
    if (flow === null) localStorage.removeItem(storageKey)
    else localStorage.setItem(storageKey, JSON.stringify(flow))
  } catch {
    // An open tab has its own copy of the flow, usable with manual email confirmation.
  }
}
