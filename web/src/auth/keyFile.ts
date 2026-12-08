import { AuthInputError } from './api.ts'
import type { AuthenticationPurpose, CreationPurpose, KeyChallenge } from './api.ts'
import { decodeBase64Url, encodeBase64Url } from './encoding.ts'

const algorithm = 'ML-DSA-87'
const encoder = new TextEncoder()
export const pinPattern = '[0-9]{8,12}'

type KeyFile = {
  version: 1
  origin: string
  credential_id: string
  salt: string
  iv: string
  ciphertext: string
}

export async function supportsKeyFiles(): Promise<boolean> {
  try {
    await globalThis.crypto.subtle.generateKey(algorithm, false, ['sign', 'verify'])
    return true
  } catch {
    return false
  }
}

function additionalData(origin: string, credentialId: string) {
  return encoder.encode(origin + '\n' + credentialId)
}

async function fileKey(passphrase: string, salt: Uint8Array<ArrayBuffer>, usage: 'encrypt' | 'decrypt') {
  const password = encoder.encode(passphrase)
  try {
    const secret = await crypto.subtle.importKey('raw', password, 'PBKDF2', false, ['deriveKey'])
    return await crypto.subtle.deriveKey(
      { name: 'PBKDF2', hash: 'SHA-256', iterations: 600_000, salt },
      secret, { name: 'AES-GCM', length: 256 }, false, [usage],
    )
  } finally {
    password.fill(0)
  }
}

export async function generateKeyFile(origin: string, passphrase: string) {
  const pair = await crypto.subtle.generateKey(algorithm, true, ['sign', 'verify']) as CryptoKeyPair
  const spki = await crypto.subtle.exportKey('spki', pair.publicKey)
  const credentialId = encodeBase64Url(await crypto.subtle.digest('SHA-256', spki))
  const salt = crypto.getRandomValues(new Uint8Array(16))
  const iv = crypto.getRandomValues(new Uint8Array(12))
  const key = await fileKey(passphrase, salt, 'encrypt')
  const pkcs8 = await crypto.subtle.exportKey('pkcs8', pair.privateKey)
  try {
    const ciphertext = await crypto.subtle.encrypt(
      { name: 'AES-GCM', iv, additionalData: additionalData(origin, credentialId), tagLength: 128 },
      key, pkcs8,
    )
    const privateKey = await crypto.subtle.importKey('pkcs8', pkcs8, algorithm, false, ['sign'])
    const file: KeyFile = {
      version: 1,
      origin,
      credential_id: credentialId,
      salt: encodeBase64Url(salt),
      iv: encodeBase64Url(iv),
      ciphertext: encodeBase64Url(ciphertext),
    }
    return { file, privateKey, publicKey: encodeBase64Url(spki) }
  } finally {
    new Uint8Array(pkcs8).fill(0)
  }
}

export async function importKeyFile(text: string, origin: string, passphrase: string) {
  let file: KeyFile
  let salt: Uint8Array<ArrayBuffer>
  let iv: Uint8Array<ArrayBuffer>
  let ciphertext: Uint8Array<ArrayBuffer>
  try {
    file = JSON.parse(text)
    if (file?.version !== 1 || typeof file.origin !== 'string'
      || typeof file.credential_id !== 'string' || typeof file.salt !== 'string'
      || typeof file.iv !== 'string' || typeof file.ciphertext !== 'string') {
      throw new Error()
    }
    salt = decodeBase64Url(file.salt)
    iv = decodeBase64Url(file.iv)
    ciphertext = decodeBase64Url(file.ciphertext)
    if (salt.length !== 16 || iv.length !== 12 || ciphertext.length <= 16
      || decodeBase64Url(file.credential_id).length !== 32) {
      throw new Error()
    }
  } catch {
    throw new AuthInputError('鍵ファイルの形式を確認してください。')
  }
  if (file.origin !== origin) throw new AuthInputError('この鍵ファイルは別のサイト用です。')

  const key = await fileKey(passphrase, salt, 'decrypt')
  try {
    const pkcs8 = await crypto.subtle.decrypt(
      { name: 'AES-GCM', iv, additionalData: additionalData(origin, file.credential_id), tagLength: 128 },
      key, ciphertext,
    )
    try {
      const privateKey = await crypto.subtle.importKey('pkcs8', pkcs8, algorithm, false, ['sign'])
      return { credentialId: file.credential_id, privateKey }
    } finally {
      new Uint8Array(pkcs8).fill(0)
    }
  } catch {
    throw new AuthInputError('鍵ファイルを開けませんでした。ファイルとファイル用パスフレーズを確認してください。')
  }
}

export async function signChallenge(
  challenge: KeyChallenge, purpose: CreationPurpose | AuthenticationPurpose, origin: string, privateKey: CryptoKey,
): Promise<string> {
  if (challenge.purpose !== purpose) throw new AuthInputError('認証手続きが一致しません。初めからやり直してください。')
  const message = ['SousARC/auth/v1', origin, purpose, challenge.challenge_id, challenge.nonce].join('\n')
  return encodeBase64Url(await crypto.subtle.sign(algorithm, privateKey, encoder.encode(message)))
}
