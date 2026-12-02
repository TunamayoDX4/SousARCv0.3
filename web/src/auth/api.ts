export type User = { key: string; id: string; display_name: string }
export type Method = 'webauthn' | 'ml-dsa-87'
export type CreationPurpose = 'register' | 'add' | 'replace'
export type AuthenticationPurpose = 'login' | 'reauth'
export type RecoveryMethod = 'email_and_code' | 'code'

type PasskeyChallenge<Options> = { challenge_id: string; method: 'webauthn'; publicKey: Options }
export type KeyChallenge = {
  challenge_id: string
  method: 'ml-dsa-87'
  purpose: CreationPurpose | AuthenticationPurpose
  nonce: string
}
export type CreateChallenge = PasskeyChallenge<PublicKeyCredentialCreationOptionsJSON> | KeyChallenge
export type GetChallenge = PasskeyChallenge<PublicKeyCredentialRequestOptionsJSON> | KeyChallenge

type PasskeyProof = { method: 'webauthn'; credential: object }
type SignatureProof = { method: 'ml-dsa-87'; signature: string; pin: string }
export type CreateProof = PasskeyProof | (SignatureProof & { public_key: string })
export type GetProof = PasskeyProof | (SignatureProof & { credential_id: string })

type Flow = { flow_id: string }
type SignedIn = { user: User }
type Actions = {
  '/register/start': [
    { id: string; display_name: string; email?: string },
    Flow & { next_step: 'verify_email' | 'register_credential' },
  ]
  '/register/email': [Flow & { email_token: string }, object]
  '/login/start': [{ id: string; method: Method }, GetChallenge]
  '/login/finish': [{ challenge_id: string; proof: GetProof }, SignedIn]
  '/profile': [{ display_name: string }, SignedIn]
  '/logout': [Record<string, never>, object]
  '/reauth/start': [{ method: Method }, GetChallenge]
  '/reauth/finish': [{ challenge_id: string; proof: GetProof }, Flow]
  '/recovery/start': [
    { id: string; method?: RecoveryMethod },
    Flow & ({ next_step: 'recovery_email'; email_hint: string } | { next_step: 'recovery_code' }),
  ]
  '/recovery/email': [Flow & { email: string }, object]
  '/recovery/verify': [Flow & { email_token?: string; recovery_code: string }, object]
  '/credentials/start': [Flow & { method: Method }, CreateChallenge]
  '/credentials/finish': [{ challenge_id: string; proof: CreateProof }, SignedIn & { recovery_codes?: string[] }]
}

export class AuthError extends Error {
  readonly code: string

  constructor(code: string) {
    super(code)
    this.code = code
  }
}

export class ConnectionError extends Error {}
export class AuthInputError extends Error {}

async function request<Result>(path: string, options: RequestInit = {}): Promise<Result> {
  let response: Response
  try {
    response = await fetch('/api/v1/auth' + path, {
      ...options,
      credentials: 'same-origin',
      cache: 'no-store',
    })
  } catch {
    throw new ConnectionError()
  }
  const payload = await response.json().catch(() => undefined)
  if (!response.ok) {
    throw new AuthError(payload?.error ?? 'unavailable')
  }
  if (payload === undefined) throw new ConnectionError()
  return payload
}

export function post<Path extends keyof Actions>(path: Path, body: Actions[Path][0], options?: Pick<RequestInit, 'signal'>) {
  return request<Actions[Path][1]>(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
    body: JSON.stringify(body),
    ...options,
  })
}

export async function authOptions(signal?: AbortSignal): Promise<{ email_delivery_enabled: boolean }> {
  const options = await request<{ email_delivery_enabled: boolean } | null>('/options', { signal })
  if (typeof options?.email_delivery_enabled !== 'boolean') throw new ConnectionError()
  return options
}

export async function currentUser(signal?: AbortSignal): Promise<User | null> {
  try {
    return await request<User>('/me', { signal })
  } catch (error) {
    if (error instanceof AuthError && error.code === 'unauthenticated') return null
    throw error
  }
}
