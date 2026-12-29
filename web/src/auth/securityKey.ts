import { AuthInputError } from './api.ts'
import { credentialJSON, creationOptions, requestOptions } from './passkey.ts'

// TypeScript 7.0.2 declares hints only on the JSON input.
type Hints = { hints?: string[] }

const errors = {
  AbortError: 'セキュリティキーの操作を中止しました。',
  NotAllowedError: '操作が完了しませんでした。キーの接続やブラウザーの表示を確認して、もう一度お試しください。',
  InvalidStateError: '登録済みの可能性があります。別のキーを選んでください。',
  NotSupportedError: 'この環境では必要な本人確認または署名方式を利用できません。FIDO2 対応のキーとブラウザーを確認してください。',
  SecurityError: '接続先と認証用ドメインの設定を確認してください。',
  Unavailable: 'このブラウザーではセキュリティキーを使用できません。',
  Incomplete: 'ブラウザーから必要な登録情報を取得できません。新しいブラウザーでお試しください。',
  Options: 'セキュリティキーの認証条件を確認できません。最初からやり直してください。',
  UnknownError: 'セキュリティキーの操作に失敗しました。接続を確認して、もう一度お試しください。',
} as const

export class SecurityKeyError extends AuthInputError {
  readonly reason: keyof typeof errors
  constructor(reason: keyof typeof errors) {
    super(errors[reason])
    this.reason = reason
  }
}

export function supportsSecurityKey() {
  return !!globalThis.isSecureContext && !!globalThis.PublicKeyCredential
    && typeof globalThis.navigator?.credentials?.create === 'function'
    && typeof globalThis.navigator?.credentials?.get === 'function'
}

async function run(
  action: () => Promise<Credential | null>,
  create: boolean,
  signal?: AbortSignal,
): Promise<object> {
  if (!supportsSecurityKey()) throw new SecurityKeyError('Unavailable')
  try {
    signal?.throwIfAborted()
    const response = await action()
    signal?.throwIfAborted()
    if (!(response instanceof PublicKeyCredential)) throw new SecurityKeyError('Incomplete')
    const json = credentialJSON(response)
    if (create) {
      const attestation = (json as { response?: Partial<AuthenticatorAttestationResponseJSON> }).response
      if (!attestation?.authenticatorData || !Number.isInteger(attestation.publicKeyAlgorithm)
        || !Array.isArray(attestation.transports)) throw new SecurityKeyError('Incomplete')
    }
    return json
  } catch (error) {
    if (signal?.aborted) throw new SecurityKeyError('AbortError')
    if (error instanceof SecurityKeyError) throw error
    const name = error instanceof DOMException ? error.name : ''
    throw new SecurityKeyError(Object.hasOwn(errors, name) ? name as keyof typeof errors : 'UnknownError')
  }
}

export function createSecurityKey(options: PublicKeyCredentialCreationOptionsJSON, signal?: AbortSignal) {
  return run(() => {
    const params = options.pubKeyCredParams
    if (params.length !== 1 || params[0].type !== 'public-key' || params[0].alg !== -7) {
      throw new SecurityKeyError('Options')
    }
    const publicKey: PublicKeyCredentialCreationOptions & Hints = creationOptions(options)
    publicKey.hints = ['security-key']
    publicKey.authenticatorSelection = {
      ...publicKey.authenticatorSelection,
      userVerification: 'required',
      authenticatorAttachment: 'cross-platform',
    }
    return navigator.credentials.create({ publicKey, signal })
  }, true, signal)
}

export function getSecurityKey(options: PublicKeyCredentialRequestOptionsJSON, signal?: AbortSignal) {
  return run(() => {
    if (!options.allowCredentials?.length) throw new SecurityKeyError('Options')
    const publicKey: PublicKeyCredentialRequestOptions & Hints = requestOptions(options)
    publicKey.hints = ['security-key']
    publicKey.userVerification = 'required'
    return navigator.credentials.get({ publicKey, signal })
  }, false, signal)
}
