import assert from 'node:assert/strict'
import { test } from 'node:test'
import { AuthError, ConnectionError, authOptions, currentUser, post, setApiTokenBatchExport } from '../src/auth/api.ts'
import { errorMessage } from '../src/auth/errors.ts'
import { createOptionsLoader, type OptionsState } from '../src/auth/optionsLoader.ts'
import { takeEmailLink } from '../src/auth/email.ts'
import { decodeBase64Url, encodeBase64Url } from '../src/auth/encoding.ts'
import { confirmedCredentialStep, readAuthFlow, startRecovery, startRegistration, storeAuthFlow, verifyRecovery } from '../src/auth/flow.ts'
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
      : Response.json({ flow_id: flowId, next_step: 'verify_email' }, { status: 202 })
  })
  const body = { id: 'mio', display_name: '澪', email: 'mio@example.test' }
  assert.deepEqual(await post('/register/start', body), { flow_id: flowId, next_step: 'verify_email' })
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

test('public auth options require an explicit boolean and use a same-origin GET', async t => {
  const signal = new AbortController().signal
  let payload: unknown = { email_delivery_enabled: false }
  t.mock.method(globalThis, 'fetch', async (url: string, options: RequestInit) => {
    assert.equal(url, '/api/v1/auth/options')
    assert.deepEqual(options, { signal, credentials: 'same-origin', cache: 'no-store' })
    return Response.json(payload)
  })
  assert.deepEqual(await authOptions(signal), { email_delivery_enabled: false, batch_export_enabled: false, api_verifier_protocols: ['http'] })
  for (const protocols of [[], ['mcp'], ['http'], ['mcp', 'http']]) {
    payload = { email_delivery_enabled: true, batch_export_enabled: true, api_verifier_protocols: protocols }
    assert.deepEqual(await authOptions(signal), payload)
  }
  for (payload of [{}, { email_delivery_enabled: 'false' }, { email_delivery_enabled: false, api_verifier_protocols: ['unknown'] },
    { email_delivery_enabled: true, batch_export_enabled: 'true' }, { email_delivery_enabled: true, batch_export_enabled: null }, null]) {
    await assert.rejects(authOptions(signal), ConnectionError)
  }
})

test('changing only batch export uses the owner session, CSRF and a 204 response', async t => {
  const signal = new AbortController().signal
  let status = 204
  let enabled = true
  t.mock.method(globalThis, 'fetch', async (url: string, options: RequestInit) => {
    assert.equal(url, '/api/v1/auth/api-tokens/a%2Fb')
    assert.deepEqual(options, {
      method: 'PATCH', credentials: 'same-origin', cache: 'no-store', signal,
      headers: { 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
      body: JSON.stringify({ batch_export: enabled }),
    })
    return status === 404 ? Response.json({ error: 'not_found' }, { status }) : new Response(null, { status })
  })
  await setApiTokenBatchExport('a/b', enabled, signal)
  enabled = false
  await setApiTokenBatchExport('a/b', enabled, signal)
  status = 404
  await assert.rejects(setApiTokenBatchExport('a/b', enabled, signal), (error: unknown) => error instanceof AuthError && error.code === 'not_found')
  status = 200
  await assert.rejects(setApiTokenBatchExport('a/b', enabled, signal), ConnectionError)
})

test('failed auth options requests leave the delivery mode unknown', async t => {
  let unavailable = true
  t.mock.method(globalThis, 'fetch', async () => {
    if (unavailable) return Response.json({ error: 'unavailable' }, { status: 503 })
    throw new TypeError('offline')
  })
  await assert.rejects(authOptions(), (error: unknown) => error instanceof AuthError && error.code === 'unavailable')
  unavailable = false
  await assert.rejects(authOptions(), ConnectionError)
})

for (const latestSucceeds of [true, false]) {
  const order = latestSucceeds ? 'late failure after success' : 'late success after failure'
  test(`only the newest public options update the screen: ${order}`, async t => {
    const first = Promise.withResolvers<Response>()
    const second = Promise.withResolvers<Response>()
    const signals: AbortSignal[] = []
    // Simulate a response already in progress even though the transport was cancelled.
    t.mock.method(globalThis, 'fetch', (_url: string, { signal }: { signal: AbortSignal }) => {
      signals.push(signal)
      return signals.length === 1 ? first.promise : second.promise
    })
    const states: OptionsState[] = []
    const loader = createOptionsLoader(state => states.push(state))
    const older = loader.loadOptions()
    const newer = loader.loadOptions()
    assert.equal(signals[0].aborted, true)
    assert.equal(signals[1].aborted, false)
    const options = { email_delivery_enabled: true, batch_export_enabled: true, api_verifier_protocols: ['mcp'] }
    const success = Response.json(options)
    const failure = Response.json({ error: 'unavailable' }, {
      status: 502, headers: { 'X-SousARC-Upstream-Error': 'dns' },
    })
    second.resolve(latestSucceeds ? success : failure)
    await newer
    if (latestSucceeds) assert.deepEqual(states.at(-1), { value: options, error: '' })
    else {
      assert.equal(states.at(-1)?.value, undefined)
      assert.match(states.at(-1)!.error, /HTTP 502.*DNS/s)
    }
    const before = states.slice()
    first.resolve(latestSucceeds ? failure : success)
    await older
    assert.deepEqual(states, before)
  })
}

test('refresh clears both settings and disposing the screen suppresses abort errors', async t => {
  const pending = Promise.withResolvers<Response>()
  const signals: AbortSignal[] = []
  const options = { email_delivery_enabled: false, batch_export_enabled: false, api_verifier_protocols: [] }
  t.mock.method(globalThis, 'fetch', async (_url: string, { signal }: { signal: AbortSignal }) => {
    signals.push(signal)
    return signals.length === 1 ? Response.json(options) : pending.promise
  })
  const states: OptionsState[] = []
  const loader = createOptionsLoader(state => states.push(state))
  await loader.loadOptions()
  const refresh = loader.loadOptions()
  loader.cancel()
  assert.equal(signals[1].aborted, true)
  pending.reject(signals[1].reason)
  await refresh
  assert.deepEqual(states, [{ error: '' }, { value: options, error: '' }, { error: '' }])
})

test('auth failures show only known upstream reasons and distinguish a 503 from a 502', async t => {
  let response: Response
  t.mock.method(globalThis, 'fetch', async () => response)
  for (const [status, reason, expected] of [
    [502, 'dns', '名前を解決できません'],
    [502, 'refused', '接続が拒否されました'],
    [502, 'timeout', 'タイムアウト'],
    [502, 'server_certificate', '原典サーバーの証明書'],
    [502, 'client_certificate', 'クライアント証明書'],
    [502, 'tls', 'TLS 通信'],
    [502, 'connect', '接続できません'],
    [502, 'transport', '応答を受け取れません'],
    [502, '', '中継に失敗'],
    [502, 'secret.invalid', '中継に失敗'],
    [502, 'constructor', '中継に失敗'],
    [503, 'dns', '原典サーバーで認証処理を完了できませんでした'],
  ] as const) {
    response = Response.json({ error: 'unavailable', detail: 'secret' }, {
      status, headers: reason ? { 'X-SousARC-Upstream-Error': reason } : {},
    })
    await assert.rejects(currentUser(), (error: unknown) => {
      assert.ok(error instanceof AuthError && error.code === 'unavailable')
      const message = errorMessage(error)
      assert.ok(message.includes(`HTTP ${status}`) && message.includes(expected))
      assert.ok(!message.includes('secret'))
      return true
    })
  }
})

test('unknown authentication codes and upstream headers are discarded at the response boundary', async t => {
  const secret = 'private-code'
  let code = ''
  t.mock.method(globalThis, 'fetch', async () => Response.json({ error: code, detail: secret }, {
    status: 502, headers: { 'X-SousARC-Upstream-Error': secret },
  }))
  for (code of [secret, 'unavailable', 'constructor']) {
    await assert.rejects(currentUser(), error => error instanceof AuthError &&
      error.upstreamError === null && !JSON.stringify(error).includes(secret) && !errorMessage(error).includes(secret))
  }
})

test('a malformed proxy response does not expose HTML or imply an upstream cause', async t => {
  t.mock.method(globalThis, 'fetch', async () => new Response('<p>secret</p>', {
    status: 502, headers: { 'X-SousARC-Upstream-Error': 'dns' },
  }))
  await assert.rejects(authOptions(), (error: unknown) => {
    const message = errorMessage(error)
    assert.match(message, /HTTP 502.*想定した形式/s)
    assert.doesNotMatch(message, /secret|DNS/)
    return true
  })
})

test('registration omits email when delivery is disabled and follows the server step', async t => {
  const bodies: unknown[] = []
  t.mock.method(globalThis, 'fetch', async (url: string, options: RequestInit) => {
    assert.equal(url, '/api/v1/auth/register/start')
    const body = JSON.parse(String(options.body))
    bodies.push(body)
    const nextStep = body.email ? 'verify_email' : 'register_credential'
    return Response.json({ flow_id: flowId, next_step: nextStep }, { status: 202 })
  })
  assert.deepEqual(await startRegistration('mio', '澪'), { step: 'register-credential', id: flowId })
  assert.deepEqual(await startRegistration('mio', '澪', 'mio@example.test'), { step: 'register-email', id: flowId })
  assert.deepEqual(bodies, [
    { id: 'mio', display_name: '澪' },
    { id: 'mio', display_name: '澪', email: 'mio@example.test' },
  ])
})

test('recovery explicitly requests the chosen method and uses the returned step', async t => {
  const bodies: unknown[] = []
  const hint = 'm***@example.test'
  t.mock.method(globalThis, 'fetch', async (url: string, options: RequestInit) => {
    assert.equal(url, '/api/v1/auth/recovery/start')
    const body = JSON.parse(String(options.body))
    bodies.push(body)
    return Response.json(body.method === 'code'
      ? { flow_id: flowId, next_step: 'recovery_code' }
      : { flow_id: flowId, next_step: 'recovery_email', email_hint: hint })
  })
  assert.deepEqual(await startRecovery('mio', 'email_and_code'), { step: 'recovery-email', id: flowId, hint })
  assert.deepEqual(await startRecovery('mio', 'code'), { step: 'recovery-code', id: flowId })
  assert.deepEqual(bodies, [{ id: 'mio', method: 'email_and_code' }, { id: 'mio', method: 'code' }])
})

test('a pending code recovery survives reload and existing saved email flows remain readable', t => {
  const descriptor = Object.getOwnPropertyDescriptor(globalThis, 'localStorage')
  const entries = new Map<string, string>()
  Object.defineProperty(globalThis, 'localStorage', {
    configurable: true,
    value: {
      getItem: (key: string) => entries.get(key) ?? null,
      setItem: (key: string, value: string) => entries.set(key, value),
      removeItem: (key: string) => entries.delete(key),
    },
  })
  t.after(() => {
    if (descriptor) Object.defineProperty(globalThis, 'localStorage', descriptor)
    else Reflect.deleteProperty(globalThis, 'localStorage')
  })
  const savedEmailFlow = { step: 'recovery-verify', id: flowId, hint: 'm***@example.test' }
  entries.set('sousarc.auth.flow', JSON.stringify(savedEmailFlow))
  assert.deepEqual(readAuthFlow(), savedEmailFlow)

  const savedCodeFlow = { step: 'recovery-code', id: flowId } as const
  storeAuthFlow(savedCodeFlow)
  assert.deepEqual(readAuthFlow(), savedCodeFlow)
  assert.equal(entries.get('sousarc.auth.flow'), JSON.stringify(savedCodeFlow))
  storeAuthFlow(null)
  assert.equal(readAuthFlow(), null)
})

test('only email recovery sends an email token when verifying a code', async t => {
  const bodies: unknown[] = []
  const code = 'c'.repeat(32)
  t.mock.method(globalThis, 'fetch', async (url: string, options: RequestInit) => {
    assert.equal(url, '/api/v1/auth/recovery/verify')
    bodies.push(JSON.parse(String(options.body)))
    return Response.json({})
  })
  await verifyRecovery({ step: 'recovery-code', id: flowId }, code, token)
  await verifyRecovery({ step: 'recovery-verify', id: flowId, hint: 'm***@example.test' }, code, token)
  assert.deepEqual(bodies, [
    { flow_id: flowId, recovery_code: code },
    { flow_id: flowId, recovery_code: code, email_token: token },
  ])
})

test('code recovery resumes only when the server confirms replacement is authorized', async t => {
  const paths: string[] = []
  const flow = { step: 'recovery-code', id: flowId } as const
  let purpose: string | undefined
  t.mock.method(globalThis, 'fetch', async (url: string, options: RequestInit) => {
    paths.push(url)
    if (url.endsWith('/recovery/verify')) throw new TypeError('response lost')
    assert.deepEqual(JSON.parse(String(options.body)), { flow_id: flowId, method: 'ml-dsa-87' })
    if (!purpose) return Response.json({ error: 'invalid_flow' }, { status: 409 })
    return Response.json({ challenge_id: flowId, nonce: token, method: 'ml-dsa-87', purpose })
  })

  assert.equal(await confirmedCredentialStep(flow), null)
  purpose = 'register'
  await assert.rejects(verifyRecovery(flow, 'c'.repeat(32), ''), ConnectionError)
  purpose = 'replace'
  await verifyRecovery(flow, 'c'.repeat(32), '')
  assert.deepEqual(await confirmedCredentialStep(flow), { step: 'replace-credential', id: flowId })
  assert.deepEqual(paths.map(path => path.slice('/api/v1/auth'.length)), [
    '/credentials/start', '/recovery/verify', '/credentials/start', '/recovery/verify',
    '/credentials/start', '/credentials/start',
  ])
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
