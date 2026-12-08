import { useCallback, useEffect, useMemo, useRef, useState, type ChangeEvent, type FormEvent, type ReactNode } from 'react'
import { AuthInputError, type Method } from './api.ts'
import { generateKeyFile, importKeyFile, pinPattern } from './keyFile.ts'

export type Capabilities = { passkey: boolean; keyFile: boolean | null }
export type RunOperation = (operation: () => Promise<void>) => void

type Authenticator = { method: 'webauthn' } | {
  method: 'ml-dsa-87'
  credentialId: string
  privateKey: CryptoKey
  pin: string
}
type NewAuthenticator = { method: 'webauthn' } | {
  method: 'ml-dsa-87'
  publicKey: string
  privateKey: CryptoKey
  pin: string
}

export type { Authenticator, NewAuthenticator }

export const idPattern = '[A-Za-z0-9_\\-]{1,32}'

export function UserIdInput() {
  return <p><label>利用者 ID <input name="id" autoComplete="username" required pattern={idPattern} /></label></p>
}

export function validateDisplayName(name: string) {
  if (!name || [...name].length > 80 || /\p{Cc}/u.test(name)) {
    throw new AuthInputError('表示名は制御文字を含まない80文字以内で入力してください。')
  }
}

export function formFields(event: FormEvent<HTMLFormElement>) {
  event.preventDefault()
  return new FormData(event.currentTarget)
}

function Methods({ capabilities, method, setMethod }: {
  capabilities: Capabilities
  method: Method
  setMethod: (method: Method) => void
}) {
  return (
    <fieldset className="account-methods">
      <legend>認証方式</legend>
      <label>
        <input type="radio" name="method" checked={method === 'webauthn'}
          disabled={!capabilities.passkey} onChange={() => setMethod('webauthn')} />
        パスキー
      </label>
      <label>
        <input type="radio" name="method" checked={method === 'ml-dsa-87'}
          disabled={capabilities.keyFile !== true} onChange={() => setMethod('ml-dsa-87')} />
        鍵ファイルと PIN（ML-DSA-87）
      </label>
      {!capabilities.passkey && <p>このブラウザではパスキーを使用できません。</p>}
      {capabilities.keyFile === false && <p>このブラウザは ML-DSA-87 に対応していないため、鍵ファイルを使用できません。</p>}
      {capabilities.keyFile === null && <p role="status">鍵ファイルへの対応を確認しています。</p>}
    </fieldset>
  )
}

function KeySecrets({ create = false }: { create?: boolean }) {
  return (
    <>
      <p><label>
        ファイル用パスフレーズ <input type="password" name="passphrase" autoComplete="off" required />
      </label></p>
      <p><label>
        PIN（数字8〜12桁） <input type="password" name="pin" autoComplete="off"
          inputMode="numeric" required pattern={pinPattern} />
      </label></p>
      {create && <p>ファイル用パスフレーズと PIN には異なる値を設定してください。</p>}
    </>
  )
}

type AuthenticatorFormProps = { capabilities: Capabilities; busy: boolean; run: RunOperation; submitLabel: string }

export function AuthenticateForm({ capabilities, busy, run, submitLabel, login, authenticate }: AuthenticatorFormProps & {
  login: boolean
  authenticate: (authenticator: Authenticator, id: string) => Promise<void>
}) {
  const [selection, setSelection] = useState<Method>()
  const method = selection ?? (!capabilities.passkey && capabilities.keyFile ? 'ml-dsa-87' : 'webauthn')
  const available = method === 'webauthn' ? capabilities.passkey : capabilities.keyFile === true

  function submit(event: FormEvent<HTMLFormElement>) {
    const data = formFields(event)
    const id = String(data.get('id') ?? '')
    if (!available) return
    run(async () => {
      if (method === 'webauthn') {
        await authenticate({ method }, id)
        return
      }
      const file = data.get('file')
      if (!(file instanceof File) || file.size === 0) {
        throw new AuthInputError('保存した鍵ファイルを選んでください。')
      }
      const key = await importKeyFile(await file.text(), location.origin, String(data.get('passphrase')))
      await authenticate({ method, ...key, pin: String(data.get('pin')) }, id)
    })
  }

  return (
    <form onSubmit={submit}>
      <fieldset disabled={busy}>
        <legend className={login ? 'account-login-legend' : undefined}>{submitLabel}</legend>
        {login && <UserIdInput />}
        <Methods capabilities={capabilities} method={method} setMethod={setSelection} />
        {method === 'ml-dsa-87' && (
          <>
            <p><label>鍵ファイル <input type="file" name="file" accept=".json,application/json" required /></label></p>
            <KeySecrets />
          </>
        )}
        <p><button disabled={!available}>{submitLabel}</button></p>
      </fieldset>
    </form>
  )
}

const keyVerificationMessages = {
  unconfirmed: '',
  checking: '鍵ファイルを確認しています。',
  confirmed: '保存した鍵ファイルを確認しました。',
  mismatch: '作成した鍵ファイルと一致しません。保存したファイルを選んでください。',
  unreadable: '鍵ファイルを読み取れませんでした。もう一度選んでください。',
}

function KeyDownload({ prepared, busy, submitLabel, finish, reset }: {
  prepared: Awaited<ReturnType<typeof generateKeyFile>>
  busy: boolean
  submitLabel: string
  finish: () => void
  reset: () => void
}) {
  const blob = useMemo(() => new Blob([JSON.stringify(prepared.file)], { type: 'application/json' }), [prepared.file])
  const fileInput = useRef<HTMLInputElement>(null)
  const [url, setUrl] = useState('')
  const [verification, setVerification] = useState<keyof typeof keyVerificationMessages>('unconfirmed')
  const clearSelection = useCallback(() => {
    if (fileInput.current) fileInput.current.value = ''
    setVerification('unconfirmed')
  }, [])

  useEffect(() => {
    const objectUrl = URL.createObjectURL(blob)
    setUrl(objectUrl)
    return () => URL.revokeObjectURL(objectUrl)
  }, [blob])

  useEffect(() => {
    const input = fileInput.current
    input?.addEventListener('cancel', clearSelection)
    return () => input?.removeEventListener('cancel', clearSelection)
  }, [clearSelection])

  async function verifyFile(event: ChangeEvent<HTMLInputElement>) {
    const file = event.currentTarget.files?.[0]
    if (!file) {
      setVerification('unconfirmed')
      return
    }
    if (file.size !== blob.size) {
      setVerification('mismatch')
      return
    }

    setVerification('checking')
    try {
      const [saved, expected] = await Promise.all([file.arrayBuffer(), blob.arrayBuffer()])
      const expectedBytes = new Uint8Array(expected)
      const matches = saved.byteLength === expected.byteLength
        && new Uint8Array(saved).every((byte, index) => byte === expectedBytes[index])
      if (fileInput.current?.files?.[0] === file) setVerification(matches ? 'confirmed' : 'mismatch')
    } catch {
      if (fileInput.current?.files?.[0] === file) setVerification('unreadable')
    }
  }

  return (
    <>
      <p>鍵ファイルを保存してから、下の欄で選んでください。ログインには、この鍵ファイル、ファイル用パスフレーズ、PIN が必要です。</p>
      {url && (
        <p><a href={url} download={`sousarc-key-${prepared.file.credential_id}.json`}>鍵ファイルを保存</a></p>
      )}
      <p><label>保存した鍵ファイル <input ref={fileInput} type="file" accept=".json,application/json" disabled={busy}
        onClick={clearSelection} onChange={verifyFile} /></label></p>
      <div role="status">{keyVerificationMessages[verification]}</div>
      <button className="account-primary" type="button" disabled={busy || verification !== 'confirmed'}
        onClick={finish}>{submitLabel}</button>{' '}
      <button type="button" disabled={busy} onClick={reset}>認証方式の選択に戻る</button>
    </>
  )
}

export function CreateAuthenticatorForm({ capabilities, busy, run, submitLabel, create, children }: AuthenticatorFormProps & {
  create: (authenticator: NewAuthenticator) => Promise<void>
  children?: ReactNode
}) {
  const [selection, setSelection] = useState<Method>()
  const [pending, setPending] = useState<{ key: Awaited<ReturnType<typeof generateKeyFile>>; pin: string }>()
  const method = selection ?? (!capabilities.passkey && capabilities.keyFile ? 'ml-dsa-87' : 'webauthn')
  const available = method === 'webauthn' ? capabilities.passkey : capabilities.keyFile === true

  function submit(event: FormEvent<HTMLFormElement>) {
    const data = formFields(event)
    if (!available) return
    run(async () => {
      if (method === 'webauthn') {
        await create({ method })
        return
      }
      const pin = String(data.get('pin'))
      const passphrase = String(data.get('passphrase'))
      if (pin === passphrase) throw new AuthInputError('ファイル用パスフレーズは PIN と異なる値を設定してください。')
      const key = await generateKeyFile(location.origin, passphrase)
      setPending({ key, pin })
    })
  }

  if (pending) {
    return (
      <KeyDownload prepared={pending.key} busy={busy} submitLabel={submitLabel}
        reset={() => setPending(undefined)}
        finish={() => run(() => create({
          method: 'ml-dsa-87', pin: pending.pin, privateKey: pending.key.privateKey, publicKey: pending.key.publicKey,
        }))} />
    )
  }

  return (
    <form onSubmit={submit}>
      <fieldset disabled={busy}>
        <legend>{submitLabel}</legend>
        {children}
        <Methods capabilities={capabilities} method={method} setMethod={setSelection} />
        {method === 'webauthn' && <p>登録したパスキーを使い、次回から端末のロック解除などで本人確認を行います。</p>}
        {method === 'ml-dsa-87' && <KeySecrets create />}
        <p><button disabled={!available}>{method === 'webauthn' ? submitLabel : '鍵ファイルを作成'}</button></p>
      </fieldset>
    </form>
  )
}
