import init, { inspect_header } from './generated/sousarc_webauthn.js'
import { decodeBase64Url, encodeBase64Url } from '../src/auth/encoding.ts'
import { createSecurityKey, getSecurityKey, SecurityKeyError, supportsSecurityKey } from '../src/auth/securityKey.ts'

export type Action = 'register' | 'login'
export type Phase = 'environment' | 'start' | 'device' | 'wasm' | 'finish' | 'clear'
type Fields = Record<string, number | string | boolean>
export type Entry = {
  at: string
  attempt: number
  elapsedMs: number
  action: Action | 'setup' | 'clear'
  phase: Phase
  outcome: 'ok' | 'waiting' | 'cancelled' | 'error'
  message: string
  data: Fields
}
export type RecordEvent = (entry: Entry) => void

const reasons = {
  context: '検証用の接続先とブラウザーのアドレスを確認してください。',
  format: 'キーの応答に必要な情報がありません。別のブラウザーでもお試しください。',
  challenge: '今回の要求と応答が一致しません。操作をやり直してください。',
  verification: '操作または本人確認が完了していません。FIDO2 対応と PIN の設定を確認してください。',
  algorithm: 'ES256 / P-256 の認証鍵を確認できませんでした。',
  credential: '登録したキーと一致しません。同じキーをお使いください。',
  proof: 'サーバーで応答を検証できませんでした。もう一度お試しください。',
  counter: '署名カウンターを確認できません。別の操作が終わってからやり直してください。',
  sequence: '登録状態が変わりました。「最初からやり直す」を選んでください。',
  expired: '検証の有効期限が切れました。「最初からやり直す」を選んでください。',
  unavailable: '検証サーバーが利用できません。起動状態を確認してください。',
  wasm: '診断モジュールを読み込めません。ページを再読み込みしてください。',
  communication: 'サーバーの応答を確認できません。接続を確認し、必要なら最初からやり直してください。',
  timeout: 'サーバーの応答がありません。起動状態を確認してください。',
}

class Problem extends Error {
  readonly reason: keyof typeof reasons
  readonly status: number
  constructor(reason: keyof typeof reasons, status = 0) {
    super(reasons[reason])
    this.reason = reason
    this.status = status
  }
}

function explain(error: unknown) {
  if (error instanceof SecurityKeyError || error instanceof Problem) return error
  return new Problem('communication')
}

// Only these normalized fields enter the UI and exported JSON.
// Never log browser objects, exception messages or HTTP bodies.
function recorder(action: Entry['action'], attempt: number, publish: RecordEvent) {
  const start = performance.now()
  return (phase: Phase, outcome: Entry['outcome'], message: string, data: Fields = {}) => {
    publish({
      at: new Date().toISOString(), attempt, elapsedMs: Math.round(performance.now() - start),
      action, phase, outcome, message, data,
    })
  }
}

export function newTab() {
  return encodeBase64Url(crypto.getRandomValues(new Uint8Array(32)))
}

export async function initialize(publish: RecordEvent) {
  const emit = recorder('setup', 0, publish)
  const browser = navigator.userAgent.match(/(?:Edg|Firefox|FxiOS|CriOS|Chrome|Version)\/\d+/g)?.at(-1) ?? 'unknown'
  const data = { browser, secure: isSecureContext, webauthn: supportsSecurityKey() }
  if (!data.webauthn) {
    emit('environment', 'error', new SecurityKeyError('Unavailable').message, data)
    return false
  }
  try {
    await init()
    emit('environment', 'ok', 'ブラウザーと WASM の準備完了', { ...data, wasm: true })
    return true
  } catch {
    emit('environment', 'error', reasons.wasm, { ...data, wasm: false })
    return false
  }
}

async function post(tab: string, path: 'start' | 'finish', body: object, signal?: AbortSignal) {
  const controller = new AbortController()
  const cancel = () => controller.abort()
  const timer = setTimeout(cancel, 15000)
  signal?.addEventListener('abort', cancel, { once: true })
  try {
    signal?.throwIfAborted()
    const response = await fetch('/lab/' + path, {
      method: 'POST', credentials: 'omit', cache: 'no-store', redirect: 'error', signal: controller.signal,
      headers: { 'Content-Type': 'application/json', 'X-SousARC-Lab': tab },
      body: JSON.stringify(body),
    })
    const result = await response.json().catch(() => undefined)
    if (!response.ok || !result) {
      const reason = typeof result?.error === 'string' && Object.hasOwn(reasons, result.error)
        ? result.error as keyof typeof reasons : 'communication'
      throw new Problem(reason, response.status)
    }
    return result
  } catch (error) {
    if (signal?.aborted) throw new SecurityKeyError('AbortError')
    if (controller.signal.aborted) throw new Problem('timeout')
    throw error
  } finally {
    clearTimeout(timer)
    signal?.removeEventListener('abort', cancel)
  }
}

const transports = new Set(['usb', 'nfc', 'ble', 'hybrid', 'internal', 'smart-card'])

function observe(credential: object, action: Action): Fields {
  const reply = credential as RegistrationResponseJSON | AuthenticationResponseJSON
  const { response, authenticatorAttachment: attachment } = reply
  const observed = inspect_header(decodeBase64Url(response.authenticatorData), 'localhost')
  if (!observed) throw new SecurityKeyError('Incomplete')
  try {
    return {
      UP: observed.up, UV: observed.uv, BE: observed.be, BS: observed.bs,
      rpMatch: observed.rp_matches, counterNonzero: observed.counter_nonzero,
      AT: observed.attested_data, ED: observed.extensions,
      attachment: attachment === 'cross-platform' || attachment === 'platform' ? attachment : 'unknown',
      ...(action === 'register' && 'publicKeyAlgorithm' in response ? {
        algorithm: response.publicKeyAlgorithm === -7 ? 'ES256' : 'other',
        transports: [...new Set(response.transports.filter(t => transports.has(t)))].join(', ') || 'unknown',
        resident: reply.clientExtensionResults?.credProps?.rk === true ? 'yes'
          : reply.clientExtensionResults?.credProps?.rk === false ? 'no' : 'unknown',
      } : {}),
    }
  } finally {
    observed.free()
  }
}

export async function testKey(tab: string, action: Action, attempt: number, signal: AbortSignal, publish: RecordEvent) {
  const emit = recorder(action, attempt, publish)
  const create = action === 'register'
  let phase: Phase = 'start'
  try {
    emit(phase, 'waiting', '検証サーバーに要求')
    const start = await post(tab, 'start', { action }, signal)
    if (start.method !== 'webauthn' || !start.publicKey || typeof start.challenge_id !== 'string'
      || !Array.isArray(create ? start.publicKey.pubKeyCredParams : start.publicKey.allowCredentials)) {
      throw new Problem('format')
    }
    if (signal.aborted) throw new SecurityKeyError('AbortError')
    phase = 'device'
    emit(phase, 'waiting', create ? 'キーに登録を要求' : 'キーに署名を要求', {
      hint: 'security-key', userVerification: 'required',
      ...(create ? { es256Only: start.publicKey.pubKeyCredParams.length === 1 && start.publicKey.pubKeyCredParams[0]?.alg === -7 }
        : { allowed: start.publicKey.allowCredentials.length }),
    })
    const credential = create ? await createSecurityKey(start.publicKey, signal)
      : await getSecurityKey(start.publicKey, signal)
    if (signal.aborted) throw new SecurityKeyError('AbortError')
    phase = 'wasm'
    emit(phase, 'ok', 'キーの応答を解析', observe(credential, action))
    phase = 'finish'
    emit(phase, 'waiting', 'サーバーで応答を検証')
    const result = await post(tab, 'finish', { challenge_id: start.challenge_id, credential })
    if (result.result !== (create ? 'registered' : 'verified')) throw new Problem('communication')
    emit(phase, 'ok', create ? '公開鍵を登録しました' : '署名を検証しました', { policy: 'ES256 / P-256', UV: true })
    return true
  } catch (error) {
    const issue = explain(error)
    emit(phase, issue.reason === 'AbortError' ? 'cancelled' : 'error', issue.message,
      { reason: issue.reason, ...(issue instanceof Problem && issue.status ? { status: issue.status } : {}) })
    return false
  }
}

export async function clearTab(tab: string, attempt: number, publish: RecordEvent) {
  const emit = recorder('clear', attempt, publish)
  try {
    const result = await post(tab, 'start', { action: 'clear' })
    if (!result.cleared) throw new Problem('communication')
    emit('clear', 'ok', 'サーバーの検証データを削除しました')
  } catch (error) {
    emit('clear', 'error', '削除を確認できません。サーバーのデータは有効期限後に破棄されます。', { reason: explain(error).reason })
  }
}
