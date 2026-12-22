import { useId, useLayoutEffect, useRef, useState, type FormEvent, type RefObject } from 'react'
import { WindowWidget } from '../widgets/WindowWidget'
import { post, type User, type VerifierProtocol } from './api.ts'
import { ApiTokenOptions } from './ApiTokenOptions.tsx'
import {
  AuthenticateForm, CreateAuthenticatorForm, validateDisplayName, type Authenticator, type Capabilities, type NewAuthenticator,
} from './AuthenticatorForms.tsx'
import { IntegrationOptions } from './IntegrationOptions.tsx'
import { headingId, pageFor, SettingsHeading, SettingsNavigation, type OptionsSelection, type SettingsPage, type SettingsTarget } from './SettingsNavigation.tsx'
import './user-options.css'

type Props = {
  user: User
  selection: OptionsSelection
  select: (target: SettingsTarget) => void
  batchExportEnabled?: boolean
  protocols?: readonly VerifierProtocol[]
  optionsError: string
  retryOptions: () => void
  capabilities: Capabilities
  busy: boolean
  saving: boolean
  runOperation: (operation: () => Promise<void>, reportError: (message: string) => void) => void
  onClose: () => void
  returnFocusRef: RefObject<HTMLButtonElement | null>
  onProfileSaved: (user: User) => void
  reauthenticate: (authenticator: Authenticator, signal?: AbortSignal) => Promise<string>
  addAuthenticator: (id: string, authenticator: NewAuthenticator, signal?: AbortSignal) => Promise<void>
}

export function UserOptions({
  user, selection, select, protocols, batchExportEnabled, optionsError, retryOptions, capabilities, busy, saving, runOperation, onClose, returnFocusRef, onProfileSaved,
  reauthenticate, addAuthenticator,
}: Props) {
  const category = pageFor(selection.target)
  const id = useId()
  const [patId, setPatId] = useState<string>()
  const lifetime = useRef<AbortController>(null)
  const [name, setName] = useState(user.display_name)
  const authenticatorPanel = useRef<HTMLElement>(null)
  const [flowId, setFlowId] = useState<string>()
  const [feedback, setFeedback] = useState<{ category: SettingsPage; message: string; error?: boolean }>()
  const profileChanged = name !== user.display_name
  const visibleFeedback = feedback?.category === category ? feedback : undefined

  useLayoutEffect(() => {
    const controller = new AbortController()
    lifetime.current = controller
    return () => controller.abort()
  }, [])

  function run(operation: (signal: AbortSignal) => Promise<void>) {
    const signal = lifetime.current?.signal
    if (!signal || signal.aborted || busy) return
    runOperation(async () => {
      document.getElementById(headingId(id, selection.target))?.focus({ preventScroll: true })
      setFeedback(undefined)
      await operation(signal)
    }, message => {
      if (!signal.aborted) setFeedback({ category, message, error: true })
    })
  }

  function openPat(tokenId: string) {
    setPatId(tokenId)
    select('permissions')
  }

  function close() {
    if (busy) return
    const fields = authenticatorPanel.current?.querySelectorAll<HTMLInputElement>('input[type="password"], input[type="file"]')
    const authChanged = flowId !== undefined || Array.from(fields ?? []).some(field => field.value !== '')
    if ((profileChanged || authChanged) && !window.confirm('未保存の変更を破棄して閉じますか？')) return
    onClose()
  }

  function saveProfile(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (!profileChanged) return
    run(async signal => {
      validateDisplayName(name)
      const result = await post('/profile', { display_name: name }, { signal })
      if (signal?.aborted) return
      onProfileSaved(result.user)
      setName(result.user.display_name)
      setFeedback({ category: 'profile', message: 'プロフィールを保存しました。' })
    })
  }

  async function verify(authenticator: Authenticator) {
    const signal = lifetime.current?.signal
    signal?.throwIfAborted()
    const id = await reauthenticate(authenticator, signal)
    if (!signal?.aborted) setFlowId(id)
  }

  async function add(id: string, authenticator: NewAuthenticator) {
    const signal = lifetime.current?.signal
    await addAuthenticator(id, authenticator, signal)
    if (signal?.aborted) return
    setFlowId(undefined)
    setFeedback({ category: 'authentication', message: '認証器を追加しました。' })
  }

  function restartAuthenticator() {
    if (!window.confirm('認証器の入力内容を破棄して再認証からやり直しますか？')) return
    setFlowId(undefined)
    setFeedback(undefined)
    document.getElementById(headingId(id, selection.target))?.focus({ preventScroll: true })
  }

  return (
    <WindowWidget mode="floating" title="ユーザオプション" className="account-options-window"
      onClose={close} closeDisabled={busy} returnFocusRef={returnFocusRef}>
      <div className="account-options">
        <div className="account-options-layout">
          <SettingsNavigation id={id} selection={selection} select={select} busy={busy} verifier={!!protocols?.length} />
          <div className="account-panel account-options-content">
            <section id={id + '-profile'} aria-labelledby={id + '-profile-heading'} hidden={category !== 'profile'}>
              <SettingsHeading id={id} target="profile" level={3} />
              <form onSubmit={saveProfile}>
                <fieldset disabled={busy || category !== 'profile'}>
                  <p><label>表示名 <input name="display_name" autoComplete="nickname" value={name}
                    required onChange={event => setName(event.currentTarget.value)} /></label></p>
                  <p><button disabled={!profileChanged}>保存</button></p>
                </fieldset>
              </form>
            </section>
            <section aria-labelledby={headingId(id, 'authentication')} hidden={category !== 'authentication'} ref={authenticatorPanel}>
              <SettingsHeading id={id} target="authentication" level={3} />
              <SettingsHeading id={id} target="loginMethods" level={4} />
              {flowId === undefined ? <>
                <p>登録済みの認証器で本人確認を行ってください。</p>
                <AuthenticateForm capabilities={capabilities} busy={busy || category !== 'authentication'}
                  run={run} login={false} submitLabel="再認証" authenticate={verify} />
              </> : <>
                <CreateAuthenticatorForm key={flowId} capabilities={capabilities} busy={busy || category !== 'authentication'}
                  run={run} submitLabel="新しい認証器を追加" create={authenticator => add(flowId, authenticator)} />
                <button type="button" disabled={busy} onClick={restartAuthenticator}>再認証からやり直す</button>
              </>}
              {category === 'authentication' && <IntegrationOptions id={id} busy={busy} run={run} openPat={openPat} batchExportEnabled={batchExportEnabled} />}
            </section>
            {category === 'api' && <section aria-labelledby={headingId(id, 'api')}>
              <SettingsHeading id={id} target="api" level={3} />
              <ApiTokenOptions id={id} busy={busy} run={run} protocols={protocols ?? []} batchExportEnabled={batchExportEnabled}
                patId={patId} openPat={openPat} clearPat={() => setPatId(undefined)} openVerifier={() => select('verifier')} />
              {!protocols && (optionsError
                ? <p role="alert">API検証の設定を取得できませんでした。{optionsError} <button type="button" onClick={retryOptions}>設定を再取得</button></p>
                : <p role="status">API検証の設定を取得しています。</p>)}
            </section>}
            <p role="status" className="account-options-status">
              {saving ? '処理中です。' : !visibleFeedback?.error && visibleFeedback?.message}
            </p>
            {visibleFeedback?.error && <p role="alert">{visibleFeedback.message}</p>}
          </div>
        </div>
      </div>
    </WindowWidget>
  )
}
