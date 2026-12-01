import { AuthInputError } from './api.ts'
import { decodeBase64Url, encodeBase64Url } from './encoding.ts'

type ExtensionsJSON = AuthenticationExtensionsClientInputsJSON & { credBlob?: string }

function decodeExtensions(extensions: ExtensionsJSON): AuthenticationExtensionsClientInputs {
  const { credBlob, largeBlob, prf, ...other } = extensions
  const decodePRF = ({ first, second }: AuthenticationExtensionsPRFValuesJSON) => ({
    first: decodeBase64Url(first),
    ...(second !== undefined && { second: decodeBase64Url(second) }),
  })
  return {
    ...other,
    ...(credBlob !== undefined && { credBlob: decodeBase64Url(credBlob) }),
    ...(largeBlob && {
      largeBlob: {
        ...largeBlob,
        write: largeBlob.write === undefined ? undefined : decodeBase64Url(largeBlob.write),
      },
    }),
    ...(prf && {
      prf: {
        eval: prf.eval && decodePRF(prf.eval),
        evalByCredential: prf.evalByCredential && Object.fromEntries(
          Object.entries(prf.evalByCredential).map(([id, value]) => [id, decodePRF(value)]),
        ),
      },
    }),
  }
}

function decodeDescriptor({ id, type, transports }: PublicKeyCredentialDescriptorJSON): PublicKeyCredentialDescriptor {
  return { id: decodeBase64Url(id), type: type as PublicKeyCredentialType, transports: transports as AuthenticatorTransport[] | undefined }
}

export function creationOptions(options: PublicKeyCredentialCreationOptionsJSON): PublicKeyCredentialCreationOptions {
  const credential = globalThis.PublicKeyCredential
  if (credential?.parseCreationOptionsFromJSON) return credential.parseCreationOptionsFromJSON(options)
  const { challenge, user, excludeCredentials, extensions, attestation, ...other } = options
  return {
    ...other,
    challenge: decodeBase64Url(challenge),
    user: { ...user, id: decodeBase64Url(user.id) },
    attestation: attestation as AttestationConveyancePreference | undefined,
    excludeCredentials: excludeCredentials?.map(decodeDescriptor),
    extensions: extensions && decodeExtensions(extensions),
  }
}

export function requestOptions(options: PublicKeyCredentialRequestOptionsJSON): PublicKeyCredentialRequestOptions {
  const credential = globalThis.PublicKeyCredential
  if (credential?.parseRequestOptionsFromJSON) return credential.parseRequestOptionsFromJSON(options)
  const { challenge, allowCredentials, extensions, userVerification, ...other } = options
  return {
    ...other,
    challenge: decodeBase64Url(challenge),
    allowCredentials: allowCredentials?.map(decodeDescriptor),
    userVerification: userVerification as UserVerificationRequirement | undefined,
    extensions: extensions && decodeExtensions(extensions),
  }
}

function encodeExtensionResult(value: unknown): unknown {
  if (value instanceof ArrayBuffer || ArrayBuffer.isView(value)) return encodeBase64Url(value)
  if (Array.isArray(value)) return value.map(encodeExtensionResult)
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.entries(value).map(([name, entry]) => [name, encodeExtensionResult(entry)]))
  }
  return value
}

export function credentialJSON(credential: PublicKeyCredential): object {
  if (typeof credential.toJSON === 'function') return credential.toJSON()
  const { response } = credential
  const clientDataJSON = encodeBase64Url(response.clientDataJSON)
  let responseJSON: object

  if ('attestationObject' in response) {
    const attestation = response as AuthenticatorAttestationResponse
    const authenticatorData = attestation.getAuthenticatorData?.()
    const publicKey = attestation.getPublicKey?.()
    responseJSON = {
      clientDataJSON,
      attestationObject: encodeBase64Url(attestation.attestationObject),
      ...(authenticatorData && { authenticatorData: encodeBase64Url(authenticatorData) }),
      ...(publicKey && { publicKey: encodeBase64Url(publicKey) }),
      publicKeyAlgorithm: attestation.getPublicKeyAlgorithm?.(),
      transports: attestation.getTransports?.() ?? [],
    }
  } else {
    const assertion = response as AuthenticatorAssertionResponse
    responseJSON = {
      clientDataJSON,
      authenticatorData: encodeBase64Url(assertion.authenticatorData),
      signature: encodeBase64Url(assertion.signature),
      ...(assertion.userHandle && { userHandle: encodeBase64Url(assertion.userHandle) }),
    }
  }
  return {
    id: credential.id,
    rawId: encodeBase64Url(credential.rawId),
    type: credential.type,
    ...(credential.authenticatorAttachment && { authenticatorAttachment: credential.authenticatorAttachment }),
    clientExtensionResults: encodeExtensionResult(credential.getClientExtensionResults()),
    response: responseJSON,
  }
}

export function supportsPasskeys(): boolean {
  return globalThis.isSecureContext && !!globalThis.PublicKeyCredential && !!navigator.credentials
}

export async function createPasskey(options: PublicKeyCredentialCreationOptionsJSON): Promise<object> {
  const publicKey = creationOptions(options)
  publicKey.authenticatorSelection = { ...publicKey.authenticatorSelection, userVerification: 'required' }
  return runPasskey(() => navigator.credentials.create({ publicKey }))
}

export async function getPasskey(options: PublicKeyCredentialRequestOptionsJSON): Promise<object> {
  const publicKey = requestOptions(options)
  publicKey.userVerification = 'required'
  return runPasskey(() => navigator.credentials.get({ publicKey }))
}

async function runPasskey(makeCredential: () => Promise<Credential | null>): Promise<object> {
  let credential: Credential | null
  try {
    credential = await makeCredential()
  } catch (error) {
    if (error instanceof DOMException && error.name === 'InvalidStateError') {
      throw new AuthInputError('このパスキーは登録済みです。別の認証器を選んでください。')
    }
    throw new AuthInputError('パスキーの操作を完了できませんでした。認証器を確認してもう一度お試しください。')
  }
  if (!(credential instanceof PublicKeyCredential)) throw new AuthInputError('パスキーを取得できませんでした。')
  return credentialJSON(credential)
}
