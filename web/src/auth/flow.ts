import { storageName } from '../publicPath.ts'
import { AuthError, ConnectionError, post, type RecoveryMethod } from './api.ts'

type CredentialStep = 'register-credential' | 'replace-credential'
type RecoveryVerification =
  | { step: 'recovery-verify'; id: string; hint: string }
  | { step: 'recovery-code'; id: string }
export type AuthFlow =
  | { step: CredentialStep | 'register-email'; id: string }
  | { step: 'recovery-email'; id: string; hint: string }
  | RecoveryVerification

const storageKey = storageName('sousarc.auth.flow')
const flowIdPattern = /^[A-Za-z0-9_-]{43}$/

export function readAuthFlow(): AuthFlow | null {
  try {
    const flow = JSON.parse(localStorage.getItem(storageKey) ?? 'null')
    if (!flow || typeof flow.id !== 'string' || !flowIdPattern.test(flow.id)) return null
    switch (flow.step) {
      case 'register-email':
      case 'register-credential':
      case 'replace-credential':
      case 'recovery-code':
        return { step: flow.step, id: flow.id }
      case 'recovery-email':
      case 'recovery-verify':
        if (typeof flow.hint === 'string') return { step: flow.step, id: flow.id, hint: flow.hint }
    }
  } catch {
    // ブラウザが保存を拒否しても、このタブのメモリで手続きを続けられる。
  }
  return null
}

export function storeAuthFlow(flow: AuthFlow | null) {
  try {
    if (flow === null) localStorage.removeItem(storageKey)
    else localStorage.setItem(storageKey, JSON.stringify(flow))
  } catch {
    // ブラウザが保存を拒否しても、手続き情報はタブのメモリに残る。
  }
}

export async function startRegistration(id: string, displayName: string, email?: string): Promise<AuthFlow> {
  const result = await post('/register/start', { id, display_name: displayName, email })
  if (typeof result?.flow_id === 'string' && flowIdPattern.test(result.flow_id)) {
    if (result.next_step === 'verify_email') return { step: 'register-email', id: result.flow_id }
    if (result.next_step === 'register_credential') return { step: 'register-credential', id: result.flow_id }
  }
  throw new ConnectionError()
}

export async function startRecovery(id: string, method: RecoveryMethod): Promise<AuthFlow> {
  const result = await post('/recovery/start', { id, method })
  if (typeof result?.flow_id === 'string' && flowIdPattern.test(result.flow_id)) {
    if (result.next_step === 'recovery_code') return { step: 'recovery-code', id: result.flow_id }
    if (result.next_step === 'recovery_email' && typeof result.email_hint === 'string') {
      return { step: 'recovery-email', id: result.flow_id, hint: result.email_hint }
    }
  }
  throw new ConnectionError()
}

export function nextCredentialStep(flow: AuthFlow): CredentialStep | undefined {
  switch (flow.step) {
    case 'register-email': return 'register-credential'
    case 'recovery-email':
    case 'recovery-verify':
    case 'recovery-code': return 'replace-credential'
    case 'register-credential':
    case 'replace-credential': return undefined
  }
}

export async function confirmedCredentialStep(flow: AuthFlow, signal?: AbortSignal): Promise<AuthFlow | null> {
  const step = nextCredentialStep(flow)
  if (!step) return null
  try {
    // Cookie と flow に結び付いた権限を、署名やセッション発行の前に確認する。
    const challenge = await post('/credentials/start', { flow_id: flow.id, method: 'ml-dsa-87' }, { signal })
    const purpose = step === 'register-credential' ? 'register' : 'replace'
    if (challenge.method === 'ml-dsa-87' && challenge.purpose === purpose) return { step, id: flow.id }
    return null
  } catch (error) {
    if (error instanceof AuthError && (error.code === 'invalid_flow' || error.code === 'forbidden')) return null
    throw error
  }
}

export async function confirmVerification(request: Promise<object>, flow: AuthFlow) {
  try {
    await request
  } catch (error) {
    // 応答の消失や値の再送時は、サーバーで確認済みかを同じ手続きで照会する。
    if (error instanceof ConnectionError || (error instanceof AuthError &&
      (error.code === 'invalid_flow' || error.code === 'unavailable'))) {
      const confirmed = await confirmedCredentialStep(flow).catch(() => null)
      if (confirmed) return
    }
    throw error
  }
}

export function verifyRecovery(flow: RecoveryVerification, code: string, emailToken: string) {
  return confirmVerification(post('/recovery/verify', {
    flow_id: flow.id,
    email_token: flow.step === 'recovery-verify' ? emailToken : undefined,
    recovery_code: code,
  }), flow)
}
