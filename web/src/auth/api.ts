import { apiMessages, upstreamMessages } from './reasons.ts'
import { apiPath } from '../publicPath.ts'

export type User = { key: string; id: string; display_name: string }
export type Method = 'webauthn' | 'ml-dsa-87'
export type CreationPurpose = 'register' | 'add' | 'replace'
export type AuthenticationPurpose = 'login' | 'reauth'
export type RecoveryMethod = 'email_and_code' | 'code'
export type ApiTokenTarget = { kind: 'book' | 'workshop'; key: string }
type GrantPermissions = {
  name: string
  target: ApiTokenTarget
  read: boolean
  write: boolean
  images?: boolean
  batch_export?: boolean
  replaces_id?: string
}
type ApiTokenInput = GrantPermissions & { sessions: boolean }
type Grant = GrantPermissions & { id: string; expires_at: number }
export type ApiToken = Grant & { sessions?: boolean }
export type OAuthGrant = Omit<Grant, 'name'> & { client_id: string; resource: string }
export type ApiTokenPage = { tokens: ApiToken[]; next_cursor?: string }
export type IssuedApiToken = Pick<ApiToken, 'id' | 'expires_at'> & { token: string }
export type VerifierProtocol = 'http' | 'mcp'
export type IntegrationKind = 'pat' | 'oauth' | 'mcp_delegation'
export type IntegrationRef = { kind: IntegrationKind; id: string }
export type Integration = IntegrationRef & ApiToken & { client_id?: string; resource?: string }
export type IntegrationPage = { items: Integration[]; next_cursor?: string | null; total: number; revision: string }
export type RevokeIntegrations = { items: IntegrationRef[] } | { all: true; revision: string }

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
  '/api-tokens': [ApiTokenInput, IssuedApiToken]
  '/integrations/revoke': [RevokeIntegrations, { revoked: number }]
}

export class AuthError extends Error {
  readonly code: string
  readonly status: number
  readonly hasErrorCode: boolean
  readonly upstreamError: string | null

  constructor(code: string | undefined, response: Response) {
    const known = code !== undefined && (Object.hasOwn(apiMessages, code)
      || code === 'unavailable' || code === 'stale_cursor' || code === 'not_found')
    const reason = known ? code : code === undefined ? 'unavailable' : 'unknown'
    super(reason)
    this.code = reason
    this.status = response.status
    this.hasErrorCode = known
    const upstream = this.status === 502 && code === 'unavailable'
      ? response.headers.get('X-SousARC-Upstream-Error') : null
    this.upstreamError = upstream && Object.hasOwn(upstreamMessages, upstream) ? upstream : null
  }
}

export class ConnectionError extends Error {}
export class AuthInputError extends Error {}

export const apiTokenNamePattern = String.raw`[A-Za-z0-9._~\-]{1,80}`
const apiTokenName = new RegExp(`^(?:${apiTokenNamePattern})$`)

export function validApiTokenName(name: string) {
  return apiTokenName.test(name)
}

async function authResponse(path: string, options: RequestInit): Promise<Response> {
  let response: Response
  try {
    response = await fetch(apiPath('/auth' + path), {
      ...options,
      credentials: 'same-origin',
      cache: 'no-store',
    })
  } catch {
    throw new ConnectionError()
  }
  if (!response.ok) {
    const payload = await response.json().catch(() => undefined)
    const code = typeof payload?.error === 'string' && payload.error ? payload.error : undefined
    throw new AuthError(code, response)
  }
  return response
}

async function request<Result>(path: string, options: RequestInit = {}): Promise<Result> {
  const response = await authResponse(path, options)
  const payload = await response.json().catch(() => undefined)
  if (payload === undefined) throw new ConnectionError()
  return payload
}

function validReadPermissions(grant: Pick<GrantPermissions, 'read' | 'images' | 'batch_export'>) {
  return !!grant && [grant.images, grant.batch_export].every(value =>
    value === undefined || value === false || (value === true && grant.read === true))
}

export async function listApiTokens(signal: AbortSignal, cursor?: string): Promise<ApiTokenPage> {
  const query = cursor === undefined ? '' : '?' + new URLSearchParams({ cursor })
  const result = await request<ApiTokenPage>('/api-tokens' + query, { signal })
  if (!Array.isArray(result?.tokens) || !result.tokens.every(validReadPermissions) || (result.next_cursor !== undefined
    && (typeof result.next_cursor !== 'string' || !result.next_cursor))) throw new ConnectionError()
  return result
}

export async function setApiTokenBatchExport(id: string, enabled: boolean, signal: AbortSignal): Promise<void> {
  const response = await authResponse('/api-tokens/' + encodeURIComponent(id), {
    method: 'PATCH', headers: { 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
    body: JSON.stringify({ batch_export: enabled }), signal,
  })
  if (response.status !== 204) throw new ConnectionError()
}

export async function revokeApiToken(id: string, signal: AbortSignal): Promise<void> {
  await authResponse('/api-tokens/' + encodeURIComponent(id), {
    method: 'DELETE', headers: { 'X-SousARC-CSRF': '1' }, signal,
  })
}

const grantKey = /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/

export async function listOAuthGrants(signal: AbortSignal, cursor?: string) {
  const query = cursor ? '?' + new URLSearchParams({ cursor }) : ''
  const result = await request<{ grants: OAuthGrant[]; next_cursor?: string | null }>('/oauth-grants' + query, { signal })
  if (!Array.isArray(result?.grants) || !result.grants.every(grant =>
    grant && typeof grant.id === 'string' && grantKey.test(grant.id)
    && typeof grant.client_id === 'string' && typeof grant.resource === 'string'
    && (grant.target?.kind === 'workshop' || grant.target?.kind === 'book')
    && typeof grant.target.key === 'string' && grantKey.test(grant.target.key)
    && validReadPermissions(grant) && typeof grant.read === 'boolean' && typeof grant.write === 'boolean'
    && Number.isSafeInteger(grant.expires_at) && Number.isFinite(new Date(grant.expires_at * 1000).getTime()),
  )) throw new ConnectionError()
  if (result.next_cursor != null && !grantKey.test(result.next_cursor)) throw new ConnectionError()
  return result
}

export async function revokeOAuthGrant(id: string, signal: AbortSignal): Promise<void> {
  if (!grantKey.test(id)) throw new AuthInputError('接続 ID が無効です。')
  await authResponse('/oauth-grants/' + id, {
    method: 'DELETE', headers: { 'X-SousARC-CSRF': '1' }, signal,
  })
}

function validIntegration(row: Integration): boolean {
  return !!row && (row.kind === 'pat' || row.kind === 'oauth' || row.kind === 'mcp_delegation')
    && grantKey.test(row.id) && typeof row.name === 'string'
    && (row.target?.kind === 'book' || row.target?.kind === 'workshop') && grantKey.test(row.target.key)
    && validReadPermissions(row) && typeof row.read === 'boolean' && typeof row.write === 'boolean' && Number.isSafeInteger(row.expires_at)
    && (row.sessions === undefined || typeof row.sessions === 'boolean')
    && Number.isFinite(new Date(row.expires_at * 1000).getTime())
    && (row.kind !== 'oauth' || (typeof row.client_id === 'string' && typeof row.resource === 'string'))
    && (row.replaces_id === undefined || grantKey.test(row.replaces_id))
}

export async function listIntegrations(signal: AbortSignal, cursor?: string): Promise<IntegrationPage> {
  const query = cursor ? '?' + new URLSearchParams({ cursor }) : ''
  const page = await request<IntegrationPage>('/integrations' + query, { signal })
  if (!Array.isArray(page?.items) || !page.items.every(validIntegration)
    || !Number.isSafeInteger(page.total) || page.total < page.items.length || typeof page.revision !== 'string'
    || !page.revision || (page.next_cursor != null && typeof page.next_cursor !== 'string')) throw new ConnectionError()
  return page
}

export async function getIntegration(ref: IntegrationRef, signal: AbortSignal): Promise<Integration> {
  const row = await request<Integration>('/integrations/' + encodeURIComponent(ref.kind) + '/' + encodeURIComponent(ref.id), { signal })
  if (!validIntegration(row) || row.kind !== ref.kind || row.id !== ref.id) throw new ConnectionError()
  return row
}

export function post<Path extends keyof Actions>(path: Path, body: Actions[Path][0], options?: Pick<RequestInit, 'signal'>) {
  return request<Actions[Path][1]>(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
    body: JSON.stringify(body),
    ...options,
  })
}

export async function authOptions(signal?: AbortSignal) {
  const options = await request<{
    email_delivery_enabled: boolean
    batch_export_enabled?: boolean
    api_verifier_protocols?: VerifierProtocol[]
  } | null>('/options', { signal })
  if (typeof options?.email_delivery_enabled !== 'boolean') throw new ConnectionError()
  const batchExport = options.batch_export_enabled
  if (batchExport !== undefined && typeof batchExport !== 'boolean') throw new ConnectionError()
  const protocols = options.api_verifier_protocols === undefined ? ['http' as const] : options.api_verifier_protocols
  if (!Array.isArray(protocols) || !protocols.every(value => value === 'http' || value === 'mcp')) throw new ConnectionError()
  return { email_delivery_enabled: options.email_delivery_enabled, batch_export_enabled: batchExport ?? false, api_verifier_protocols: protocols }
}

export async function currentUser(signal?: AbortSignal): Promise<User | null> {
  try {
    return await request<User>('/me', { signal })
  } catch (error) {
    if (error instanceof AuthError && error.code === 'unauthenticated') return null
    throw error
  }
}
