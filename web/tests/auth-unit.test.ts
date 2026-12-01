import assert from 'node:assert/strict'
import { test } from 'node:test'
import { AuthError, currentUser, post } from '../src/auth/api.ts'
import { takeEmailLink } from '../src/auth/email.ts'
import { decodeBase64Url, encodeBase64Url } from '../src/auth/encoding.ts'
import { generateKeyFile, importKeyFile, signChallenge } from '../src/auth/keyFile.ts'
import { creationOptions, credentialJSON, requestOptions } from '../src/auth/passkey.ts'
import type { KeyChallenge } from '../src/auth/api.ts'

const origin = 'https://localhost:8443'
const flowId = 'a'.repeat(43)
const token = 'b'.repeat(43)

test('auth requests use the same origin and POST the CSRF header and JSON', async t => {
  const calls: { url: string; options: RequestInit }[] = []
  t.mock.method(globalThis, 'fetch', async (url: string, options: RequestInit) => {
    calls.push({ url, options })
    return url.endsWith('/me')
      ? Response.json({ error: 'unauthenticated' }, { status: 401 })
      : Response.json({ flow_id: flowId }, { status: 202 })
  })
  const body = { id: 'mio', display_name: '澪', email: 'mio@example.test' }
  assert.deepEqual(await post('/register/start', body), { flow_id: flowId })
  assert.equal(await currentUser(), null)
  assert.deepEqual(calls[0], {
    url: '/api/v1/auth/register/start',
    options: {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
      body: JSON.stringify(body),
      credentials: 'same-origin',
      cache: 'no-store',
    },
  })
  assert.equal(calls[1].url, '/api/v1/auth/me')
  assert.equal(calls[1].options.credentials, 'same-origin')
  assert.equal(calls[1].options.method, undefined)
})

test('a rejected proof is distinct from an absent session', async t => {
  t.mock.method(globalThis, 'fetch', async () => Response.json({ error: 'invalid_proof' }, { status: 401 }))
  await assert.rejects(post('/login/start', { id: 'mio', method: 'webauthn' }), (error: unknown) =>
    error instanceof AuthError && error.code === 'invalid_proof')
})

test('email tokens are removed from the current history entry even for malformed links', () => {
  const state = { previous: 'state' }
  const changes: unknown[] = []
  const history = { state, replaceState: (...args: unknown[]) => { changes.push(args) } }
  const location = { hash: '#other', pathname: '/', search: '?example=1' }
  assert.equal(takeEmailLink(location, history), null)
  assert.deepEqual(changes, [])
  location.hash = `#auth=email&flow_id=${flowId}&email_token=${token}`
  assert.deepEqual(takeEmailLink(location, history), { flowId, token })
  location.hash = '#auth=email&email_token=malformed'
  assert.equal(takeEmailLink(location, history), 'invalid')
  assert.deepEqual(changes, [[state, '', '/?example=1'], [state, '', '/?example=1']])
})

test('base64url binary values round trip without padding', () => {
  const input = Uint8Array.of(0, 251, 255)
  assert.equal(encodeBase64Url(input.subarray(1)), '-_8')
  assert.deepEqual(decodeBase64Url('APv_'), input)
  for (const invalid of ['YQ=', 'YQ\n', 'YR', 'Y']) assert.throws(() => decodeBase64Url(invalid))
})

test('passkey options decode challenge, user ID, credential IDs, and binary extensions without native JSON helpers', () => {
  const descriptor = { id: '_w', type: 'public-key', transports: ['usb'] }
  const creation = creationOptions({
    challenge: 'YWJj',
    user: { id: 'AAE', name: 'mio', displayName: '澪' },
    rp: { id: 'localhost', name: 'SousARC' },
    pubKeyCredParams: [{ alg: -7, type: 'public-key' }],
    authenticatorSelection: { userVerification: 'required' },
    excludeCredentials: [descriptor],
  })
  assert.deepEqual(creation.challenge, Uint8Array.of(97, 98, 99))
  assert.deepEqual(creation.user.id, Uint8Array.of(0, 1))
  assert.deepEqual(creation.excludeCredentials, [{ ...descriptor, id: Uint8Array.of(255) }])
  assert.equal(creation.authenticatorSelection?.userVerification, 'required')
  const request = requestOptions({
    challenge: '-_8',
    allowCredentials: [descriptor],
    extensions: { largeBlob: { write: 'AQ' }, prf: { evalByCredential: { _w: { first: 'Ag', second: 'Aw' } } } },
    userVerification: 'required',
  })
  assert.deepEqual(request.challenge, Uint8Array.of(251, 255))
  assert.deepEqual(request.allowCredentials, [{ ...descriptor, id: Uint8Array.of(255) }])
  assert.deepEqual(request.extensions?.largeBlob?.write, Uint8Array.of(1))
  assert.deepEqual(request.extensions?.prf?.evalByCredential?._w, { first: Uint8Array.of(2), second: Uint8Array.of(3) })
  assert.equal(request.userVerification, 'required')
})

test('native passkey JSON serialization takes precedence over the fallback', () => {
  const json = { id: 'native' }
  const credential = { toJSON: () => json } as unknown as PublicKeyCredential
  assert.equal(credentialJSON(credential), json)
})

test('passkey assertion and attestation serialize binary response fields', () => {
  const buffer = (n: number) => Uint8Array.of(n).buffer
  const common = {
    id: 'AQ',
    rawId: buffer(1),
    type: 'public-key',
    authenticatorAttachment: 'platform',
    getClientExtensionResults: () => ({ prf: { results: { first: buffer(9) } } }),
  }
  const assertion = {
    ...common,
    response: { clientDataJSON: buffer(2), authenticatorData: buffer(3), signature: buffer(4), userHandle: null },
  }
  assert.deepEqual(credentialJSON(assertion as unknown as PublicKeyCredential), {
    id: 'AQ',
    rawId: 'AQ',
    type: 'public-key',
    authenticatorAttachment: 'platform',
    clientExtensionResults: { prf: { results: { first: 'CQ' } } },
    response: { clientDataJSON: 'Ag', authenticatorData: 'Aw', signature: 'BA' },
  })
  const attestation = {
    ...common,
    response: {
      clientDataJSON: buffer(2),
      attestationObject: buffer(5),
      getAuthenticatorData: () => buffer(6),
      getPublicKey: () => buffer(7),
      getPublicKeyAlgorithm: () => -7,
      getTransports: () => ['internal'],
    },
  }
  const result = credentialJSON(attestation as unknown as PublicKeyCredential)
  assert.deepEqual(Reflect.get(result, 'response'), {
    clientDataJSON: 'Ag',
    attestationObject: 'BQ',
    authenticatorData: 'Bg',
    publicKey: 'Bw',
    publicKeyAlgorithm: -7,
    transports: ['internal'],
  })
})

test('ML-DSA key files round trip and authenticate the public key hash, origin, and challenge', async () => {
  const passphrase = '保管用 e\u0301'
  const { file, privateKey, publicKey } = await generateKeyFile(origin, passphrase)
  const spki = decodeBase64Url(publicKey)
  assert.equal(file.version, 1)
  assert.equal(file.origin, origin)
  assert.equal(file.credential_id, encodeBase64Url(await crypto.subtle.digest('SHA-256', spki)))
  assert.equal(decodeBase64Url(file.salt).length, 16)
  assert.equal(decodeBase64Url(file.iv).length, 12)
  assert.equal(privateKey.extractable, false)

  const serialized = JSON.stringify(file)
  const imported = await importKeyFile(serialized, origin, passphrase)
  assert.equal(imported.privateKey.extractable, false)
  assert.equal(imported.credentialId, file.credential_id)
  await assert.rejects(importKeyFile(serialized, 'https://localhost:8444', passphrase), /別のサイト/)
  await assert.rejects(importKeyFile(serialized, origin, passphrase.normalize('NFC')), /鍵ファイルを開けません/)
  await assert.rejects(importKeyFile(JSON.stringify({ ...file, credential_id: 'A'.repeat(43) }), origin, passphrase),
    /鍵ファイルを開けません/)
  await assert.rejects(importKeyFile(JSON.stringify({ ...file, version: 2 }), origin, passphrase), /形式/)

  const challenge: KeyChallenge = {
    method: 'ml-dsa-87', challenge_id: flowId, nonce: token, purpose: 'login',
  }
  await assert.rejects(signChallenge(challenge, 'reauth', origin, imported.privateKey), /手続きが一致しません/)
  const signature = decodeBase64Url(await signChallenge(challenge, 'login', origin, imported.privateKey))
  assert.equal(signature.length, 4627)
  const verificationKey = await crypto.subtle.importKey('spki', spki, 'ML-DSA-87', false, ['verify'])
  const expected = new TextEncoder().encode(`SousARC/auth/v1\n${origin}\nlogin\n${flowId}\n${token}`)
  assert.equal(await crypto.subtle.verify('ML-DSA-87', verificationKey, signature, expected), true)
})
