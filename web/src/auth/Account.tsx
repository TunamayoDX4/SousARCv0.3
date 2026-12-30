import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from 'react'
import { storageName } from '../publicPath.ts'
import {
  AuthError, AuthInputError, ConnectionError, currentUser, post,
  type AuthenticationPurpose, type CreateChallenge, type CreateProof, type CreationPurpose, type GetChallenge, type GetProof,
  type RecoveryMethod, type User,
} from './api.ts'
import {
  AuthenticateForm, CreateAuthenticatorForm, UserIdInput, formFields, validateDisplayName,
  type Authenticator, type NewAuthenticator,
} from './AuthenticatorForms.tsx'
import { errorMessage } from './errors.ts'
import { createOptionsLoader, type OptionsState } from './optionsLoader.ts'
import { UserOptions } from './UserOptions.tsx'
import type { OptionsSelection, SettingsTarget } from './SettingsNavigation.tsx'
import { takeEmailLink, type EmailLink } from './email.ts'
import { oauthReturn } from './oauthReturn.ts'
import {
  confirmedCredentialStep, confirmVerification, nextCredentialStep, readAuthFlow, startRecovery, startRegistration,
  storeAuthFlow, verifyRecovery, type AuthFlow,
} from './flow.ts'
import { signChallenge, supportsKeyFiles } from './keyFile.ts'
import { createPasskey, getPasskey, supportsPasskeys } from './passkey.ts'
import { createSecurityKey, getSecurityKey, supportsSecurityKey } from './securityKey.ts'
import { ContextMenu } from '../reader/ContextMenu'
import { forgetTabs } from '../reader/tabs.ts'
import { forgetOwnerDrafts, setAuthenticatedDraftOwner } from '../editor/draftStore.ts'
import { AccountImages } from '../images/AccountImages.tsx'
import './account.css'

export type { User } from './api.ts'

type Screen = 'login' | 'register' | 'recovery'
const emailTokenPattern = '[A-Za-z0-9_\\-]{43}'
const recoveryCodePattern = '[A-Za-z0-9_\\-]{32}'
const recoveryDeliveryNotice = 'メール配送は停止中です。登録時にメールを確認した方は、配送の再開後に登録先のメールと復旧コードで復旧してください。'

async function confirmSession<Result>(request: Promise<Result>, recover: (user: User | null) => Result | undefined) {
  try {
    return await request
  } catch (error) {
    if (error instanceof ConnectionError) {
      const user = await currentUser().catch(() => undefined)
      if (user !== undefined) {
        const result = recover(user)
        if (result !== undefined) return result
      }
    }
    throw error
  }
}

async function makeProof(challenge: GetChallenge, authenticator: Authenticator, purpose: AuthenticationPurpose): Promise<GetProof> {
  if (challenge.method === 'webauthn' && authenticator.method === 'webauthn') {
    const key = authenticator.securityKey
    const credential = key ? await getSecurityKey(challenge.publicKey, key.signal) : await getPasskey(challenge.publicKey)
    key?.complete()
    return { method: 'webauthn', credential }
  }
  if (challenge.method === 'ml-dsa-87' && authenticator.method === 'ml-dsa-87') {
    const signature = await signChallenge(challenge, purpose, location.origin, authenticator.privateKey)
    return { method: 'ml-dsa-87', credential_id: authenticator.credentialId, signature, pin: authenticator.pin }
  }
  throw new AuthInputError('認証方式が一致しません。初めからやり直してください。')
}


async function makeCreationProof(challenge: CreateChallenge, authenticator: NewAuthenticator, purpose: CreationPurpose): Promise<CreateProof> {
  if (challenge.method === 'webauthn' && authenticator.method === 'webauthn') {
    const key = authenticator.securityKey
    const credential = key ? await createSecurityKey(challenge.publicKey, key.signal) : await createPasskey(challenge.publicKey)
    key?.complete()
    return { method: 'webauthn', credential }
  }
  if (challenge.method === 'ml-dsa-87' && authenticator.method === 'ml-dsa-87') {
    const signature = await signChallenge(challenge, purpose, location.origin, authenticator.privateKey)
    return { method: 'ml-dsa-87', public_key: authenticator.publicKey, signature, pin: authenticator.pin }
  }
  throw new AuthInputError('認証方式が一致しません。初めからやり直してください。')
}

function EmailAddressInput() {
  return <p><label>メールアドレス <input name="email" type="email" autoComplete="email" maxLength={254} required /></label></p>
}

function AccountPage({ children }: { children: ReactNode }) {
  return (
    <div className="account-page">
      <header className="account-header"><strong>SousARC</strong></header>
      <main>
        <section className="account-panel" aria-label="アカウント">{children}</section>
      </main>
    </div>
  )
}

function RecoveryCodes({ codes, dismiss }: { codes: string[]; dismiss: () => void }) {
  return (
    <section className="account-recovery-codes" aria-label="復旧コード">
      <h2>復旧コード</h2>
      <p>復旧コードは今回だけ表示されます。すべて安全な場所に保存してください。復旧にはこのうち未使用の1個が必要です。</p>
      <p>メールなしで登録した場合は復旧コードだけで復旧できます。登録時にメールを確認した場合は、復旧時にも登録先のメールの確認が必要です。</p>
      <ul>{codes.map(code => <li key={code}><code>{code}</code></li>)}</ul>
      <button type="button" onClick={dismiss}>復旧コードを保存しました</button>
    </section>
  )
}

function UserMenu({ name, busy, trigger, openOptions, openImages, logout }: {
  name: string
  busy: boolean
  trigger: RefObject<HTMLButtonElement | null>
  openOptions: (target: SettingsTarget) => void
  openImages: () => void
  logout: () => void
}) {
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null)
  return <>
    <button type="button" ref={trigger} className="reader-user" title={name} disabled={busy}
      aria-haspopup="menu" aria-expanded={anchor !== null}
      onClick={event => setAnchor(anchor ? null : event.currentTarget)}>
      <span>{name}</span>
    </button>
    {anchor && <ContextMenu anchor={{ placement: 'bottom-end', trigger: anchor }} label="ユーザメニュー"
      onClose={() => setAnchor(null)} items={[
        { kind: 'action', label: 'オプション', disabled: busy, run: () => openOptions('profile') },
        { kind: 'action', label: '認証方法の追加', disabled: busy, run: () => openOptions('loginMethods') },
        { kind: 'action', label: '画像管理', disabled: busy, run: openImages },
        { kind: 'action', label: 'ログアウト', danger: true, disabled: busy, run: logout },
      ]} />}
  </>
}

export default function Account({ children }: { children: (user: User, controls: React.ReactNode, batchExportEnabled: boolean) => React.ReactNode }) {
  const [user, setUser] = useState<User | null>(null)
  const [checked, setChecked] = useState(false)
  const [{ value: publicOptions, error: optionsError }, setPublicOptions] = useState<OptionsState>({ error: '' })
  const emailDeliveryEnabled = publicOptions?.email_delivery_enabled
  const optionsLoader = useRef<ReturnType<typeof createOptionsLoader>>(null)
  const [screen, setScreen] = useState<Screen>('login')
  const [flow, setFlow] = useState(readAuthFlow)
  const [link, setLink] = useState<EmailLink | 'invalid' | null>(null)
  const [recoveryMethod, setRecoveryMethod] = useState<RecoveryMethod>('email_and_code')
  const [recoveryToken, setRecoveryToken] = useState('')
  const [codes, setCodes] = useState<string[]>()
  const [options, setOptions] = useState<OptionsSelection | null>(null)
  const [imageOwner, setImageOwner] = useState<string | null>(null)
  const [passkey] = useState(supportsPasskeys)
  const [securityKey] = useState(supportsSecurityKey)
  const [keyFile, setKeyFile] = useState<boolean | null>(null)
  const [pending, setPending] = useState<'account' | 'options' | null>(null)
  const busy = pending !== null
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const operationRunning = useRef(false)
  const sessionChannel = useRef<BroadcastChannel | null>(null)
  const draftOwner = useRef<string | null>(null)
  const draftCleanup = useRef<Promise<void> | null>(null)
  const reloading = useRef(false)
  const userButton = useRef<HTMLButtonElement>(null)
  const capabilities = { passkey, securityKey, keyFile }

  const rememberFlow = useCallback((next: AuthFlow | null) => {
    storeAuthFlow(next)
    setFlow(next)
  }, [])

  const loadOptions = useCallback(() => {
    void optionsLoader.current?.loadOptions()
  }, [])

  const checkDraftOwner = useCallback(async (owner: string | null, freshLogin = false) => {
    draftOwner.current = owner
    try {
      await setAuthenticatedDraftOwner(owner, freshLogin)
    } catch {
      setError('端末に保存した下書きを確認できませんでした。ブラウザの保存領域を確認してください。')
    }
  }, [])

  const clearDrafts = useCallback(() => {
    const previous = draftOwner.current
    draftOwner.current = null
    if (previous) {
      draftCleanup.current = forgetOwnerDrafts(previous).catch(() => {
        setError('端末に保存した下書きを消去できませんでした。ブラウザの保存領域を確認してください。')
      })
    }
    // A late 401 must wait for the same deletion as logout. Reloading sooner
    // can interrupt the transaction and the notification to the other tabs.
    return draftCleanup.current ?? Promise.resolve()
  }, [])

  const resolveSession = useCallback(async (signal?: AbortSignal) => {
    loadOptions()
    const activeUser = await currentUser(signal)
    if (signal?.aborted) return
    await checkDraftOwner(activeUser?.key ?? null)
    if (signal?.aborted) return
    if (activeUser) {
      rememberFlow(null)
    } else {
      forgetTabs()
      const saved = readAuthFlow()
      if (saved) {
        try {
          const confirmed = await confirmedCredentialStep(saved, signal)
          if (signal?.aborted) return
          const latest = readAuthFlow()
          if (confirmed && latest?.id === saved.id) rememberFlow(confirmed)
          else setFlow(latest)
        } catch (error) {
          if (signal?.aborted) return
          setError(errorMessage(error))
        }
      }
    }
    setUser(activeUser)
    setChecked(true)
  }, [rememberFlow, checkDraftOwner, loadOptions])

  useLayoutEffect(() => {
    function captureLink() {
      const emailLink = takeEmailLink(location, history)
      if (emailLink !== null) setLink(emailLink)
    }
    captureLink()
    window.addEventListener('hashchange', captureLink)
    return () => window.removeEventListener('hashchange', captureLink)
  }, [])

  useEffect(() => {
    const controller = new AbortController()
    const loader = createOptionsLoader(setPublicOptions)
    optionsLoader.current = loader
    void resolveSession(controller.signal).catch(error => {
      if (!controller.signal.aborted) setError(errorMessage(error))
    })
    return () => {
      controller.abort()
      loader.cancel()
      optionsLoader.current = null
    }
  }, [resolveSession])

  useEffect(() => {
    if (!checked || !user || busy || codes) return
    const destination = oauthReturn(location.search)
    if (destination) location.replace(destination)
  }, [checked, user, busy, codes])

  const reloadSession = useCallback((expired: boolean) => {
    if (reloading.current) return
    reloading.current = true
    forgetTabs()
    setChecked(false)
    setUser(null)
    setCodes(undefined)
    setOptions(null)
    setImageOwner(null)
    setRecoveryToken('')
    if (expired) void clearDrafts().then(() => window.location.reload())
    else window.location.reload()
  }, [clearDrafts])

  useEffect(() => {
    // 同じブラウザのタブは Cookie を共有する。利用者が変わったら古い本文と進行中の処理も破棄する。
    const channel = typeof BroadcastChannel === 'function' ? new BroadcastChannel(storageName('sousarc-session')) : null
    sessionChannel.current = channel
    const changed = () => reloadSession(false)
    const expired = () => reloadSession(true)
    channel?.addEventListener('message', changed)
    window.addEventListener('sousarc-session-expired', expired)
    return () => {
      channel?.close()
      sessionChannel.current = null
      window.removeEventListener('sousarc-session-expired', expired)
    }
  }, [reloadSession])

  const userKey = user?.key
  useEffect(() => {
    let pending: AbortController | null = null
    function recheck() {
      if (!userKey) return
      pending?.abort()
      const controller = new AbortController()
      pending = controller
      void currentUser(controller.signal).then(active => {
        if (!controller.signal.aborted && active?.key !== userKey) reloadSession(true)
      }).catch(() => {
        // 通信失敗時は、次のフォーカスや表示復帰時に再確認する。
      }).finally(() => {
        if (pending === controller) pending = null
      })
    }
    function visible() {
      if (document.visibilityState === 'visible') recheck()
    }
    function restored(event: PageTransitionEvent) {
      if (!event.persisted) return
      if (userKey) recheck()
      else reloadSession(false)
    }
    window.addEventListener('focus', recheck)
    document.addEventListener('visibilitychange', visible)
    window.addEventListener('pageshow', restored)
    return () => {
      pending?.abort()
      window.removeEventListener('focus', recheck)
      document.removeEventListener('visibilitychange', visible)
      window.removeEventListener('pageshow', restored)
    }
  }, [reloadSession, userKey])

  useEffect(() => {
    let active = true
    void supportsKeyFiles().then(supported => {
      if (active) setKeyFile(supported)
    })
    return () => { active = false }
  }, [])

  const run = useCallback((operation: () => Promise<void>, refreshOptionsOn?: 'invalid_request' | 'unavailable',
    reportOptionsError?: (message: string) => void) => {
    if (operationRunning.current) return
    operationRunning.current = true
    setPending(reportOptionsError ? 'options' : 'account')
    if (!reportOptionsError) {
      setError('')
      setNotice('')
    }
    void operation().catch(async error => {
      if (reloading.current) return
      if (error instanceof AuthError && error.code === refreshOptionsOn) loadOptions()
      const message = errorMessage(error)
      if (reportOptionsError) reportOptionsError(message)
      else setError(message)
      if (error instanceof AuthError && error.code === 'unauthenticated') {
        setError(message)
        setNotice('')
        const purged = clearDrafts()
        forgetTabs()
        setUser(null)
        setOptions(null)
        setImageOwner(null)
        setCodes(undefined)
        setScreen('login')
        await purged
      }
    }).finally(() => {
      operationRunning.current = false
      setPending(null)
    })
  }, [loadOptions, clearDrafts])

  const verifyRegistration = useCallback(async (id: string, token: string) => {
    await confirmVerification(
      post('/register/email', { flow_id: id, email_token: token }),
      { step: 'register-email', id },
    )
    rememberFlow({ step: 'register-credential', id })
  }, [rememberFlow])

  useEffect(() => {
    if (!link || !checked || busy || operationRunning.current) return
    setLink(null)
    if (user) return
    const saved = readAuthFlow() ?? flow
    if (link === 'invalid' || !saved || saved.id !== link.flowId) {
      setError('このメールリンクで手続きを続けられません。手続きを開始したブラウザを開いてください。')
      return
    }
    if (saved.step === 'register-email') {
      setFlow(saved)
      run(() => verifyRegistration(saved.id, link.token))
    } else if (saved.step === 'recovery-email' || saved.step === 'recovery-verify') {
      rememberFlow({ ...saved, step: 'recovery-verify' })
      setRecoveryToken(link.token)
      setError('')
      setNotice('')
    } else {
      setFlow(saved)
    }
  }, [busy, checked, flow, link, rememberFlow, run, user, verifyRegistration])

  function navigate(next: Screen) {
    rememberFlow(null)
    setRecoveryToken('')
    setRecoveryMethod('email_and_code')
    setScreen(next)
    setError('')
    setNotice('')
  }

  async function resumeVerification(saved: AuthFlow) {
    const confirmed = await confirmedCredentialStep(saved)
    if (!confirmed) {
      throw new AuthInputError('再開できる手続きを確認できませんでした。画面の確認手順を続けるか、手続きをやり直してください。')
    }
    setRecoveryToken('')
    rememberFlow(confirmed)
  }

  async function signedIn(activeUser: User) {
    forgetTabs()
    rememberFlow(null)
    setRecoveryToken('')
    await checkDraftOwner(activeUser.key, true)
    setUser(activeUser)
    setOptions(null)
    setImageOwner(null)
    setScreen('login')
    sessionChannel.current?.postMessage('changed')
  }

  async function login(authenticator: Authenticator, id: string) {
    const signal = authenticator.method === 'webauthn' ? authenticator.securityKey?.signal : undefined
    const challenge = await post('/login/start', { id, method: authenticator.method }, { signal })
    const proof = await makeProof(challenge, authenticator, 'login')
    const result = await confirmSession(
      post('/login/finish', { challenge_id: challenge.challenge_id, proof }),
      activeUser => activeUser?.id === id ? { user: activeUser } : undefined,
    )
    await signedIn(result.user)
  }

  async function reauthenticate(authenticator: Authenticator, signal?: AbortSignal) {
    const startSignal = authenticator.method === 'webauthn' ? authenticator.securityKey?.signal ?? signal : signal
    const challenge = await post('/reauth/start', { method: authenticator.method }, { signal: startSignal })
    signal?.throwIfAborted()
    const proof = await makeProof(challenge, authenticator, 'reauth')
    signal?.throwIfAborted()
    const result = await post('/reauth/finish', { challenge_id: challenge.challenge_id, proof }, { signal })
    return result.flow_id
  }

  async function prepareAuthenticator(id: string, purpose: CreationPurpose, authenticator: NewAuthenticator, signal?: AbortSignal) {
    const startSignal = authenticator.method === 'webauthn' ? authenticator.securityKey?.signal ?? signal : signal
    const challenge = await post('/credentials/start', { flow_id: id, method: authenticator.method }, { signal: startSignal })
    signal?.throwIfAborted()
    const proof = await makeCreationProof(challenge, authenticator, purpose)
    signal?.throwIfAborted()
    return { challenge_id: challenge.challenge_id, proof }
  }

  async function addAuthenticator(id: string, authenticator: NewAuthenticator, signal?: AbortSignal) {
    const fields = await prepareAuthenticator(id, 'add', authenticator, signal)
    await post('/credentials/finish', fields, { signal })
  }

  async function enroll(id: string, purpose: 'register' | 'replace', authenticator: NewAuthenticator) {
    const fields = await prepareAuthenticator(id, purpose, authenticator)
    const finish = post('/credentials/finish', fields)
    const result = await confirmSession<Awaited<typeof finish>>(
      finish, activeUser => activeUser ? { user: activeUser } : undefined,
    )
    await signedIn(result.user)
    setCodes(result.recovery_codes)
    if (!result.recovery_codes) {
      setNotice('ログイン状態を確認しました。完了の応答が失われたため、復旧コードを表示できません。')
    }
  }

  async function logout() {
    await confirmSession(post('/logout', {}), activeUser => activeUser === null ? {} : undefined)
    forgetTabs()
    const purged = clearDrafts()
    setUser(null)
    setCodes(undefined)
    setOptions(null)
    setImageOwner(null)
    navigate('login')
    await purged
    sessionChannel.current?.postMessage('changed')
  }

  const feedback = (
    <>
      {pending === 'account' && <p role="status">処理中です。</p>}
      {error && <p role="alert">{error}</p>}
      {notice && <p role="status">{notice}</p>}
    </>
  )

  if (!checked) {
    return (
      <AccountPage>
        {feedback}
        {!error && !busy && <p role="status">ログイン状態を確認しています。</p>}
        {error && <button type="button" disabled={busy} onClick={() => run(resolveSession)}>再接続</button>}
      </AccountPage>
    )
  }

  if (user) {
    const openOptions = (target: SettingsTarget) => {
      if (!operationRunning.current) setOptions({ target })
    }
    const openImages = () => {
      if (!operationRunning.current) setImageOwner(user.key)
    }
    const controls = (
      <section className="reader-account" aria-label="アカウント操作">
        <UserMenu name={user.display_name} busy={busy} trigger={userButton} openOptions={openOptions}
          openImages={openImages} logout={() => run(logout)} />
      </section>
    )
    return (
      <div className="signed-in">
        <div className="account-messages">
          {feedback}
          {codes && <RecoveryCodes codes={codes} dismiss={() => setCodes(undefined)} />}
        </div>
        {children(user, controls, publicOptions?.batch_export_enabled ?? false)}
        {imageOwner === user.key && <AccountImages onClose={() => setImageOwner(null)} returnFocusRef={userButton} />}
        {options && <UserOptions key={'options-' + user.key} user={user} selection={options} select={openOptions}
          batchExportEnabled={publicOptions?.batch_export_enabled}
          protocols={publicOptions?.api_verifier_protocols} optionsError={optionsError} retryOptions={loadOptions}
          capabilities={capabilities} busy={busy} saving={pending === 'options'}
          runOperation={(operation, reportError) => run(operation, undefined, reportError)}
          onClose={() => setOptions(null)} returnFocusRef={userButton}
          onProfileSaved={saved => setUser(current => current?.key === saved.key ? saved : current)}
          reauthenticate={reauthenticate} addAuthenticator={addAuthenticator} />}
      </div>
    )
  }

  const optionsFeedback = optionsError ? (
    <>
      <p role="alert">メール配送の設定を確認できませんでした。{error === optionsError ? '' : optionsError}</p>
      <button type="button" disabled={busy} onClick={() => {
        setError('')
        loadOptions()
      }}>設定を再取得</button>
    </>
  ) : <p role="status">メール配送の設定を確認しています。</p>

  // 設定の再取得中も入力欄をマウントしたままにし、手動再試行後も入力を保つ。
  const deliveryUnknown = emailDeliveryEnabled === undefined
  let form: ReactNode
  let heading: string
  if (flow?.step === 'register-email') {
    heading = '登録メールを確認'
    form = (
      <form onSubmit={event => {
        const data = formFields(event)
        run(() => verifyRegistration(flow.id, String(data.get('email_token'))))
      }}>
        <fieldset disabled={busy}>
          <legend>メールの確認値を入力</legend>
          <p>確認メールを送信しました。このブラウザでメールのリンクを開くか、確認値を入力してください。</p>
          <p><label>メール確認値 <input name="email_token" type="password" autoComplete="off"
            required pattern={emailTokenPattern} /></label></p>
          <button>メールを確認</button>
        </fieldset>
      </form>
    )
  } else if (flow?.step === 'recovery-email') {
    heading = '復旧メールを送信'
    form = (
      <form onSubmit={event => {
        const data = formFields(event)
        if (!emailDeliveryEnabled) return
        run(async () => {
          await post('/recovery/email', { flow_id: flow.id, email: String(data.get('email')) })
          rememberFlow({ ...flow, step: 'recovery-verify' })
        }, 'unavailable')
      }}>
        <fieldset hidden={!emailDeliveryEnabled} disabled={busy || !emailDeliveryEnabled}>
          <legend>登録メールアドレスの確認</legend>
          <p>登録先のヒント {flow.hint}</p>
          <EmailAddressInput />
          <button>復旧メールを送信</button>
        </fieldset>
        {!emailDeliveryEnabled && <>
          {emailDeliveryEnabled === false ? <p>{recoveryDeliveryNotice}</p> : optionsFeedback}
          <button type="button" disabled={busy} onClick={() => {
            rememberFlow({ ...flow, step: 'recovery-verify' })
          }}>受信済みの確認値を入力</button>
        </>}
      </form>
    )
  } else if (flow?.step === 'recovery-verify' || flow?.step === 'recovery-code') {
    heading = '復旧を確認'
    const usesEmail = flow.step === 'recovery-verify'
    form = (
      <>
        {usesEmail && emailDeliveryEnabled !== false && (
          <p>入力したアドレスが登録先と一致すれば、確認メールが届きます。このブラウザでリンクを開くか、確認値を入力してください。</p>
        )}
        {!usesEmail && (
          <p>メールなしで登録した方は、保存した未使用の復旧コードを1個入力してください。</p>
        )}
        {emailDeliveryEnabled === false && (
          <p>{usesEmail
            ? 'メール配送は停止中です。受信済みのリンクまたは確認値は有効期限内に使えます。'
            : recoveryDeliveryNotice}</p>
        )}
        <form onSubmit={event => {
          const data = formFields(event)
          run(async () => {
            await verifyRecovery(flow, String(data.get('recovery_code')), recoveryToken)
            setRecoveryToken('')
            rememberFlow({ step: 'replace-credential', id: flow.id })
          })
        }}>
          <fieldset disabled={busy}>
            <legend>{usesEmail ? 'メール確認値と復旧コードの入力' : '復旧コードの入力'}</legend>
            {usesEmail && (
              <p><label>メール確認値 <input name="email_token" type="password" autoComplete="off"
                required pattern={emailTokenPattern} value={recoveryToken}
                onChange={event => setRecoveryToken(event.currentTarget.value)} /></label></p>
            )}
            <p><label>復旧コード <input name="recovery_code" type="password" autoComplete="off"
              required pattern={recoveryCodePattern} /></label></p>
            <button>復旧を確認</button>
          </fieldset>
        </form>
        {usesEmail && emailDeliveryEnabled === true && (
          <button type="button" disabled={busy} onClick={() => {
            setRecoveryToken('')
            setError('')
            rememberFlow({ ...flow, step: 'recovery-email' })
          }}>復旧メールを送り直す</button>
        )}
        {usesEmail && emailDeliveryEnabled === undefined && optionsFeedback}
      </>
    )
  } else if (flow) {
    const replacing = flow.step === 'replace-credential'
    heading = replacing ? '認証器の再登録' : '認証器の登録'
    form = (
      <CreateAuthenticatorForm key={flow.id} capabilities={capabilities} busy={busy} run={run}
        submitLabel={replacing ? '新しい認証器を再登録' : '認証器を登録'}
        create={authenticator => enroll(flow.id, replacing ? 'replace' : 'register', authenticator)}>
        {replacing && <p>新しい認証器を登録すると、以前の認証器とセッションがすべて失効します。</p>}
      </CreateAuthenticatorForm>
    )
  } else if (screen === 'register') {
    heading = '新規登録'
    form = (
      <form onSubmit={event => {
        const data = formFields(event)
        if (deliveryUnknown) return
        run(async () => {
          const displayName = String(data.get('display_name'))
          validateDisplayName(displayName)
          const email = emailDeliveryEnabled ? String(data.get('email')) : undefined
          rememberFlow(await startRegistration(String(data.get('id')), displayName, email))
        }, 'invalid_request')
      }}>
        <fieldset hidden={deliveryUnknown} disabled={busy || deliveryUnknown}>
          <legend>登録情報</legend>
          <UserIdInput />
          <p><label>表示名 <input name="display_name" autoComplete="nickname" required /></label></p>
          {emailDeliveryEnabled !== false ? <EmailAddressInput /> : (
            <p>メールなしで登録します。復旧には、認証器の登録後に表示される復旧コードが必要です。</p>
          )}
          <button>{emailDeliveryEnabled ? '確認メールを送信' : '認証器の登録へ'}</button>
        </fieldset>
        {deliveryUnknown && optionsFeedback}
      </form>
    )
  } else if (screen === 'recovery') {
    heading = 'アカウントの復旧'
    form = (
      <form onSubmit={event => {
        const data = formFields(event)
        if (deliveryUnknown) return
        run(async () => {
          const method = emailDeliveryEnabled ? recoveryMethod : 'code'
          rememberFlow(await startRecovery(String(data.get('id')), method))
        }, 'unavailable')
      }}>
        <fieldset hidden={deliveryUnknown} disabled={busy || deliveryUnknown}>
          <legend>復旧する利用者 ID</legend>
          <UserIdInput />
          {emailDeliveryEnabled ? (
            <fieldset className="account-methods">
              <legend>復旧方式</legend>
              <label>
                <input type="radio" name="recovery_method" checked={recoveryMethod === 'email_and_code'}
                  onChange={() => setRecoveryMethod('email_and_code')} />
                メールと復旧コード
              </label>
              <label>
                <input type="radio" name="recovery_method" checked={recoveryMethod === 'code'}
                  onChange={() => setRecoveryMethod('code')} />
                メールなしで登録した方
              </label>
            </fieldset>
          ) : <p>{recoveryDeliveryNotice}</p>}
          <button>復旧を開始</button>
        </fieldset>
        {deliveryUnknown && optionsFeedback}
      </form>
    )
  } else {
    heading = 'ログイン'
    form = <AuthenticateForm capabilities={capabilities} busy={busy} run={run} login submitLabel="ログイン" authenticate={login} />
  }

  return (
    <AccountPage>
      <h1>{heading}</h1>
      {feedback}
      {form}
      <div className="account-actions">
        {flow && nextCredentialStep(flow) && (
          <button type="button" disabled={busy} onClick={() => run(() => resumeVerification(flow))}>
            確認済みの手続きを続ける
          </button>
        )}
        {flow || screen !== 'login'
          ? <button type="button" disabled={busy} onClick={() => navigate('login')}>ログインに戻る</button>
          : (
            <>
              <button type="button" disabled={busy} onClick={() => navigate('register')}>新規登録</button>
              <button type="button" disabled={busy} onClick={() => navigate('recovery')}>アカウントを復旧</button>
            </>
          )}
      </div>
    </AccountPage>
  )
}
