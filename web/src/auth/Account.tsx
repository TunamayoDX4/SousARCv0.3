import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import {
  AuthError, AuthInputError, ConnectionError, currentUser, post,
  type AuthenticationPurpose, type CreateChallenge, type CreateProof, type CreationPurpose, type GetChallenge, type GetProof, type User,
} from './api.ts'
import {
  AuthenticateForm, CreateAuthenticatorForm, UserIdInput, formFields, type Authenticator, type NewAuthenticator,
} from './AuthenticatorForms.tsx'
import { readEmailFlow, storeEmailFlow, takeEmailLink, type EmailFlow, type EmailLink } from './email.ts'
import { signChallenge, supportsKeyFiles } from './keyFile.ts'
import { createPasskey, getPasskey, supportsPasskeys } from './passkey.ts'
import './account.css'

export type { User } from './api.ts'

type Screen = 'login' | 'register' | 'recovery'
type Addition = 'reauth' | { id: string } | null
const emailTokenPattern = '[A-Za-z0-9_\\-]{43}'
const recoveryCodePattern = '[A-Za-z0-9_\\-]{32}'

const apiMessages: Record<string, string> = {
  invalid_request: '入力内容を確認してください。',
  forbidden: '手続きを開始したブラウザで操作してください。必要な場合は手続きを初めからやり直してください。',
  unauthenticated: 'セッションの有効期限が切れました。ログインしてください。',
  invalid_proof: '認証を確認できませんでした。入力内容や認証器を確認してください。',
  invalid_flow: '手続きの期限が切れたか、使用済みです。続行できない場合は手続きを初めからやり直してください。',
  already_registered: 'この利用者 ID または認証器は登録済みです。',
  rate_limited: '試行回数の上限に達しました。時間をおいてお試しください。',
  unavailable: '認証サービスを利用できません。時間をおいてお試しください。',
}

function errorMessage(error: unknown) {
  if (error instanceof AuthInputError) return error.message
  if (error instanceof AuthError && Object.hasOwn(apiMessages, error.code)) return apiMessages[error.code]
  if (error instanceof ConnectionError) return '通信に失敗しました。接続を確認してもう一度お試しください。'
  return '認証操作を完了できませんでした。もう一度お試しください。'
}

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

function nextCredentialStep(flow: EmailFlow) {
  switch (flow.step) {
    case 'register-email': return 'register-credential'
    case 'recovery-email':
    case 'recovery-verify': return 'replace-credential'
  }
}

async function confirmedCredentialStep(flow: EmailFlow, signal?: AbortSignal): Promise<EmailFlow | null> {
  const step = nextCredentialStep(flow)
  if (!step) return null
  try {
    // Cookie と flow に結び付いた権限を、署名やセッション発行の前に確認する。
    const challenge = await post('/credentials/start', { flow_id: flow.id, method: 'ml-dsa-87' }, { signal })
    const purpose = step === 'register-credential' ? 'register' : 'replace'
    if (challenge.method === 'ml-dsa-87' && challenge.purpose === purpose) return { step, id: flow.id }
    return null
  } catch (error) {
    if (error instanceof AuthError && (error.code === 'invalid_flow' || error.code === 'forbidden')) return null
    throw error
  }
}

async function confirmEmailVerification(request: Promise<object>, flow: EmailFlow) {
  try {
    await request
  } catch (error) {
    // 応答が失われた場合や、直前の試行で確認値を消費済みの場合は同じ手続きを照会する。
    if (error instanceof ConnectionError || (error instanceof AuthError &&
      (error.code === 'invalid_flow' || error.code === 'unavailable'))) {
      const confirmed = await confirmedCredentialStep(flow).catch(() => null)
      if (confirmed) return
    }
    throw error
  }
}

async function makeProof(challenge: GetChallenge, authenticator: Authenticator, purpose: AuthenticationPurpose): Promise<GetProof> {
  if (challenge.method === 'webauthn' && authenticator.method === 'webauthn') {
    return { method: 'webauthn', credential: await getPasskey(challenge.publicKey) }
  }
  if (challenge.method === 'ml-dsa-87' && authenticator.method === 'ml-dsa-87') {
    const signature = await signChallenge(challenge, purpose, location.origin, authenticator.privateKey)
    return { method: 'ml-dsa-87', credential_id: authenticator.credentialId, signature, pin: authenticator.pin }
  }
  throw new AuthInputError('認証方式が一致しません。初めからやり直してください。')
}


async function makeCreationProof(challenge: CreateChallenge, authenticator: NewAuthenticator, purpose: CreationPurpose): Promise<CreateProof> {
  if (challenge.method === 'webauthn' && authenticator.method === 'webauthn') {
    return { method: 'webauthn', credential: await createPasskey(challenge.publicKey) }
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
    <section aria-label="復旧コード">
      <h2>復旧コード</h2>
      <p>復旧コードは今回だけ表示されます。すべて安全な場所に保存してください。復旧にはこのうち未使用の1個が必要です。</p>
      <ul>{codes.map(code => <li key={code}><code>{code}</code></li>)}</ul>
      <button type="button" onClick={dismiss}>復旧コードを保存しました</button>
    </section>
  )
}

export default function Account({ children }: { children: (user: User, controls: React.ReactNode) => React.ReactNode }) {
  const [user, setUser] = useState<User | null>(null)
  const [checked, setChecked] = useState(false)
  const [screen, setScreen] = useState<Screen>('login')
  const [flow, setFlow] = useState(readEmailFlow)
  const [link, setLink] = useState<EmailLink | 'invalid' | null>(null)
  const [recoveryToken, setRecoveryToken] = useState('')
  const [codes, setCodes] = useState<string[]>()
  const [addition, setAddition] = useState<Addition>(null)
  const [passkey] = useState(supportsPasskeys)
  const [keyFile, setKeyFile] = useState<boolean | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const operationRunning = useRef(false)
  const sessionChannel = useRef<BroadcastChannel | null>(null)
  const capabilities = { passkey, keyFile }

  const rememberFlow = useCallback((next: EmailFlow | null) => {
    storeEmailFlow(next)
    setFlow(next)
  }, [])

  const resolveSession = useCallback(async (signal?: AbortSignal) => {
    const activeUser = await currentUser(signal)
    if (signal?.aborted) return
    if (activeUser) {
      rememberFlow(null)
    } else {
      const saved = readEmailFlow()
      if (saved) {
        try {
          const confirmed = await confirmedCredentialStep(saved, signal)
          if (signal?.aborted) return
          const latest = readEmailFlow()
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
  }, [rememberFlow])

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
    void resolveSession(controller.signal).catch(error => {
      if (!controller.signal.aborted) setError(errorMessage(error))
    })
    return () => controller.abort()
  }, [resolveSession])

  const reloadSession = useCallback(() => {
    setChecked(false)
    setUser(null)
    setCodes(undefined)
    setAddition(null)
    setRecoveryToken('')
    window.location.reload()
  }, [])

  useEffect(() => {
    // 同じブラウザのタブは Cookie を共有する。利用者が変わったら古い本文と進行中の処理も破棄する。
    const channel = typeof BroadcastChannel === 'function' ? new BroadcastChannel('sousarc-session') : null
    sessionChannel.current = channel
    channel?.addEventListener('message', reloadSession)
    window.addEventListener('sousarc-session-expired', reloadSession)
    return () => {
      channel?.close()
      sessionChannel.current = null
      window.removeEventListener('sousarc-session-expired', reloadSession)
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
        if (!controller.signal.aborted && active?.key !== userKey) reloadSession()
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
      else reloadSession()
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

  const run = useCallback((operation: () => Promise<void>) => {
    if (operationRunning.current) return
    operationRunning.current = true
    setBusy(true)
    setError('')
    setNotice('')
    void operation().catch(error => {
      if (error instanceof AuthError && error.code === 'unauthenticated') {
        setUser(null)
        setAddition(null)
        setCodes(undefined)
        setScreen('login')
      }
      setError(errorMessage(error))
    }).finally(() => {
      operationRunning.current = false
      setBusy(false)
    })
  }, [])

  const verifyRegistration = useCallback(async (id: string, token: string) => {
    await confirmEmailVerification(
      post('/register/email', { flow_id: id, email_token: token }),
      { step: 'register-email', id },
    )
    rememberFlow({ step: 'register-credential', id })
  }, [rememberFlow])

  useEffect(() => {
    if (!link || !checked || busy || operationRunning.current) return
    setLink(null)
    if (user) return
    const saved = readEmailFlow() ?? flow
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
    setScreen(next)
    setError('')
    setNotice('')
  }

  async function resumeVerification(saved: EmailFlow) {
    const confirmed = await confirmedCredentialStep(saved)
    if (!confirmed) {
      throw new AuthInputError('再開できる手続きを確認できませんでした。メールの確認手順を続けるか、手続きをやり直してください。')
    }
    setRecoveryToken('')
    rememberFlow(confirmed)
  }

  function signedIn(activeUser: User) {
    rememberFlow(null)
    setRecoveryToken('')
    setUser(activeUser)
    setAddition(null)
    setScreen('login')
    sessionChannel.current?.postMessage('changed')
  }

  async function login(authenticator: Authenticator, id: string) {
    const challenge = await post('/login/start', { id, method: authenticator.method })
    const proof = await makeProof(challenge, authenticator, 'login')
    const result = await confirmSession(
      post('/login/finish', { challenge_id: challenge.challenge_id, proof }),
      activeUser => activeUser?.id === id ? { user: activeUser } : undefined,
    )
    signedIn(result.user)
  }

  async function reauthenticate(authenticator: Authenticator) {
    const challenge = await post('/reauth/start', { method: authenticator.method })
    const proof = await makeProof(challenge, authenticator, 'reauth')
    const result = await post('/reauth/finish', { challenge_id: challenge.challenge_id, proof })
    setAddition({ id: result.flow_id })
  }

  async function enroll(id: string, purpose: CreationPurpose, authenticator: NewAuthenticator) {
    const challenge = await post('/credentials/start', { flow_id: id, method: authenticator.method })
    const proof = await makeCreationProof(challenge, authenticator, purpose)
    const finish = post('/credentials/finish', { challenge_id: challenge.challenge_id, proof })
    if (purpose === 'add') {
      await finish
      setAddition(null)
      setNotice('認証器を追加しました。')
      return
    }
    const result = await confirmSession<Awaited<typeof finish>>(
      finish, activeUser => activeUser ? { user: activeUser } : undefined,
    )
    signedIn(result.user)
    setCodes(result.recovery_codes)
    if (!result.recovery_codes) {
      setNotice('ログイン状態を確認しました。完了の応答が失われたため、復旧コードを表示できません。')
    }
  }

  async function logout() {
    await confirmSession(post('/logout', {}), activeUser => activeUser === null ? {} : undefined)
    setUser(null)
    setCodes(undefined)
    setAddition(null)
    navigate('login')
    sessionChannel.current?.postMessage('changed')
  }

  const feedback = (
    <>
      {busy && <p role="status">処理中です。</p>}
      {error && <p role="alert">{error}</p>}
      {notice && <p role="status">{notice}</p>}
    </>
  )

  if (!checked) {
    return (
      <AccountPage>
        {feedback}
        {!error && !busy && <p role="status">ログイン状態を確認しています。</p>}
        {error && <button type="button" disabled={busy} onClick={() => run(() => resolveSession())}>再接続</button>}
      </AccountPage>
    )
  }

  if (user) {
    const controls = (
      <section aria-label="アカウント操作">
        <button type="button" disabled={busy} onClick={() => run(logout)}>ログアウト</button>{' '}
        {addition === null && (
          <button type="button" disabled={busy} onClick={() => {
            setError('')
            setNotice('')
            setAddition('reauth')
          }}>認証器を追加</button>
        )}
        {addition === 'reauth' && (
          <>
            <p>登録済みの認証器で本人確認を行ってください。</p>
            <AuthenticateForm capabilities={capabilities} busy={busy} run={run} login={false}
              submitLabel="再認証" authenticate={reauthenticate} />
          </>
        )}
        {addition && addition !== 'reauth' && (
          <CreateAuthenticatorForm key={addition.id} capabilities={capabilities} busy={busy} run={run}
            submitLabel="新しい認証器を追加" create={authenticator => enroll(addition.id, 'add', authenticator)} />
        )}
        {addition && (
          <button type="button" disabled={busy} onClick={() => {
            setError('')
            setAddition(null)
          }}>認証器の追加を中止</button>
        )}
      </section>
    )
    return (
      <>
        {feedback}
        {codes && <RecoveryCodes codes={codes} dismiss={() => setCodes(undefined)} />}
        {children(user, controls)}
      </>
    )
  }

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
        run(async () => {
          await post('/recovery/email', { flow_id: flow.id, email: String(data.get('email')) })
          rememberFlow({ ...flow, step: 'recovery-verify' })
        })
      }}>
        <fieldset disabled={busy}>
          <legend>登録メールアドレスの確認</legend>
          <p>登録先のヒント {flow.hint}</p>
          <EmailAddressInput />
          <button>復旧メールを送信</button>
        </fieldset>
      </form>
    )
  } else if (flow?.step === 'recovery-verify') {
    heading = '復旧を確認'
    form = (
      <>
        <p>入力したアドレスが登録先と一致すれば、確認メールが届きます。このブラウザでリンクを開くか、確認値を入力してください。</p>
        <form onSubmit={event => {
          const data = formFields(event)
          run(async () => {
            await confirmEmailVerification(post('/recovery/verify', {
              flow_id: flow.id, email_token: recoveryToken, recovery_code: String(data.get('recovery_code')),
            }), flow)
            setRecoveryToken('')
            rememberFlow({ step: 'replace-credential', id: flow.id })
          })
        }}>
          <fieldset disabled={busy}>
            <legend>メール確認値と復旧コードの入力</legend>
            <p><label>メール確認値 <input name="email_token" type="password" autoComplete="off"
              required pattern={emailTokenPattern} value={recoveryToken}
              onChange={event => setRecoveryToken(event.currentTarget.value)} /></label></p>
            <p><label>復旧コード <input name="recovery_code" type="password" autoComplete="off"
              required pattern={recoveryCodePattern} /></label></p>
            <button>復旧を確認</button>
          </fieldset>
        </form>
        <button type="button" disabled={busy} onClick={() => {
          setRecoveryToken('')
          setError('')
          rememberFlow({ ...flow, step: 'recovery-email' })
        }}>復旧メールを送り直す</button>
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
        run(async () => {
          const displayName = String(data.get('display_name'))
          if (!displayName || [...displayName].length > 80 || /\p{Cc}/u.test(displayName)) {
            throw new AuthInputError('表示名は制御文字を含まない80文字以内で入力してください。')
          }
          const result = await post('/register/start', {
            id: String(data.get('id')), display_name: displayName, email: String(data.get('email')),
          })
          rememberFlow({ step: 'register-email', id: result.flow_id })
        })
      }}>
        <fieldset disabled={busy}>
          <legend>登録情報</legend>
          <UserIdInput />
          <p><label>表示名 <input name="display_name" autoComplete="nickname" required /></label></p>
          <EmailAddressInput />
          <button>確認メールを送信</button>
        </fieldset>
      </form>
    )
  } else if (screen === 'recovery') {
    heading = 'アカウントの復旧'
    form = (
      <form onSubmit={event => {
        const data = formFields(event)
        run(async () => {
          const result = await post('/recovery/start', { id: String(data.get('id')) })
          rememberFlow({ step: 'recovery-email', id: result.flow_id, hint: result.email_hint })
        })
      }}>
        <fieldset disabled={busy}>
          <legend>復旧する利用者 ID</legend>
          <UserIdInput />
          <button>復旧を開始</button>
        </fieldset>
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
