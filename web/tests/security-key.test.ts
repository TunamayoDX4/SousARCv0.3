import assert from 'node:assert/strict'
import { test, type TestContext } from 'node:test'
import {
  createSecurityKey, getSecurityKey, SecurityKeyError, supportsSecurityKey,
} from '../src/auth/securityKey.ts'

const create: PublicKeyCredentialCreationOptionsJSON = {
  challenge: 'YQ', rp: { id: 'localhost', name: 'Test' },
  user: { id: 'Yg', name: 'test', displayName: 'Test' },
  pubKeyCredParams: [{ type: 'public-key', alg: -7 }],
  authenticatorSelection: { residentKey: 'discouraged', userVerification: 'preferred' },
  excludeCredentials: [{ type: 'public-key', id: 'Yw' }],
}
const get: PublicKeyCredentialRequestOptionsJSON = {
  challenge: 'ZA', rpId: 'localhost', allowCredentials: [{ type: 'public-key', id: 'Yw' }],
}

function browser(t: TestContext, credentials: object, secure = true) {
  class MockCredential {
    toJSON() {
      return { response: { authenticatorData: 'ZQ', publicKeyAlgorithm: -7, transports: ['usb'] } }
    }
  }
  for (const [key, value] of Object.entries({
    isSecureContext: secure, PublicKeyCredential: MockCredential, navigator: { credentials },
  })) {
    const original = Object.getOwnPropertyDescriptor(globalThis, key)
    Object.defineProperty(globalThis, key, { value, configurable: true })
    t.after(() => {
      if (original) Object.defineProperty(globalThis, key, original)
      else Reflect.deleteProperty(globalThis, key)
    })
  }
  return new MockCredential()
}

test('外付けの選択と UV を要求し、リスト、非常駐設定と中止用の signal を維持する', async t => {
  const args: CredentialCreationOptions[] = []
  const requests: CredentialRequestOptions[] = []
  const response = browser(t, {
    create: async (o: CredentialCreationOptions) => { args.push(o); return response },
    get: async (o: CredentialRequestOptions) => { requests.push(o); return response },
  })
  assert.equal(supportsSecurityKey(), true)
  const { signal } = new AbortController()
  await createSecurityKey(create, signal)
  await getSecurityKey(get, signal)
  const creation = args[0].publicKey!
  const login = requests[0].publicKey!
  assert.deepEqual(creation.authenticatorSelection, {
    authenticatorAttachment: 'cross-platform', residentKey: 'discouraged', userVerification: 'required',
  })
  assert.deepEqual(creation.pubKeyCredParams, [{ type: 'public-key', alg: -7 }])
  assert.equal(login.userVerification, 'required')
  for (const options of [...args, ...requests]) {
    assert.deepEqual(Reflect.get(options.publicKey!, 'hints'), ['security-key'])
    assert.equal(options.signal, signal)
  }
  assert.deepEqual(creation.excludeCredentials?.[0].id, login.allowCredentials?.[0].id)
  assert.equal(create.authenticatorSelection?.userVerification, 'preferred')
  assert.equal(get.userVerification, undefined)
})

test('RSA を含む要求や利用者に結び付かない要求では認証器を呼び出さない', async t => {
  const interact = t.mock.fn()
  browser(t, { create: interact, get: interact })
  await assert.rejects(createSecurityKey({ ...create, pubKeyCredParams: [
    ...create.pubKeyCredParams, { type: 'public-key', alg: -257 },
  ] }), { reason: 'Options' })
  await assert.rejects(getSecurityKey({ ...get, allowCredentials: [] }), { reason: 'Options' })
  assert.equal(interact.mock.callCount(), 0)
})

test('中止後の遅延応答を破棄し、端末由来の例外メッセージを含めない', async t => {
  const controller = new AbortController()
  const response = browser(t, {
    create: async () => { controller.abort(); return response },
    get: async () => { throw new DOMException('LOCAL_PRIVATE_VALUE', 'NotAllowedError') },
  })
  await assert.rejects(createSecurityKey(create, controller.signal), { reason: 'AbortError' })
  await assert.rejects(getSecurityKey(get), error =>
    error instanceof SecurityKeyError && error.reason === 'NotAllowedError' && !error.message.includes('LOCAL_PRIVATE_VALUE'))
})

test('保護されていない環境ではキーにアクセスしない', async t => {
  const interact = t.mock.fn()
  browser(t, { create: interact, get: interact }, false)
  assert.equal(supportsSecurityKey(), false)
  await assert.rejects(createSecurityKey(create), { reason: 'Unavailable' })
  await assert.rejects(getSecurityKey(get), { reason: 'Unavailable' })
  assert.equal(interact.mock.callCount(), 0)
})
