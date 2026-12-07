import { useId, useLayoutEffect, useRef, useState, type FormEvent, type RefObject } from 'react'
import { WindowWidget } from '../widgets/WindowWidget'
import { post, type User } from './api.ts'
import { ApiTokenOptions } from './ApiTokenOptions.tsx'
import {
  AuthenticateForm, CreateAuthenticatorForm, validateDisplayName, type Authenticator, type Capabilities, type NewAuthenticator,
} from './AuthenticatorForms.tsx'
import './user-options.css'

const categoryLabels = {
  profile: 'プロフィール',
  authenticator: '認証器',
  externalApi: '外部API',
} as const

export type OptionsCategory = keyof typeof categoryLabels
export type OptionsSelection = { category: OptionsCategory }
const categories: OptionsCategory[] = ['profile', 'authenticator', 'externalApi']

type Props = {
  user: User
  selection: OptionsSelection
  selectCategory: (category: OptionsCategory) => void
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

function CategoryNavigation({ id, selection, selectCategory, busy }: Pick<Props, 'selection' | 'selectCategory' | 'busy'> & {
  id: string
}) {
  const activeCategory = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => {
    activeCategory.current?.focus()
  }, [selection])

  return (
    <nav aria-label="ユーザオプションのカテゴリ">
      {categories.map(category => {
        const selected = category === selection.category
        return <button key={category} type="button" ref={selected ? activeCategory : undefined}
          aria-controls={id + '-' + category} aria-pressed={selected} disabled={busy}
          onClick={() => selectCategory(category)}>{categoryLabels[category]}</button>
      })}
    </nav>
  )
}

export function UserOptions({
  user, selection, selectCategory, capabilities, busy, saving, runOperation, onClose, returnFocusRef, onProfileSaved,
  reauthenticate, addAuthenticator,
}: Props) {
  const { category } = selection
  const id = useId()
  const activeHeading = useRef<HTMLHeadingElement>(null)
  const lifetime = useRef<AbortController>(null)
  const [name, setName] = useState(user.display_name)
  const authenticatorPanel = useRef<HTMLElement>(null)
  const [flowId, setFlowId] = useState<string>()
  const [feedback, setFeedback] = useState<{ category: OptionsCategory; message: string; error?: boolean }>()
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
      activeHeading.current?.focus({ preventScroll: true })
      setFeedback(undefined)
      await operation(signal)
    }, message => {
      if (!signal.aborted) setFeedback({ category, message, error: true })
    })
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
    setFeedback({ category: 'authenticator', message: '認証器を追加しました。' })
  }

  function restartAuthenticator() {
    if (!window.confirm('認証器の入力内容を破棄して再認証からやり直しますか？')) return
    setFlowId(undefined)
    setFeedback(undefined)
    activeHeading.current?.focus({ preventScroll: true })
  }

  return (
    <WindowWidget mode="floating" title="ユーザオプション" className="account-options-window"
      onClose={close} closeDisabled={busy} returnFocusRef={returnFocusRef}>
      <div className="account-options">
        <div className="account-options-layout">
          <CategoryNavigation id={id} selection={selection} selectCategory={selectCategory} busy={busy} />
          <div className="account-panel account-options-content">
            <section id={id + '-profile'} aria-labelledby={id + '-profile-heading'} hidden={category !== 'profile'}>
              <h3 id={id + '-profile-heading'} ref={category === 'profile' ? activeHeading : undefined}
                tabIndex={-1}>{categoryLabels.profile}</h3>
              <form onSubmit={saveProfile}>
                <fieldset disabled={busy || category !== 'profile'}>
                  <p><label>表示名 <input name="display_name" autoComplete="nickname" value={name}
                    required onChange={event => setName(event.currentTarget.value)} /></label></p>
                  <p><button disabled={!profileChanged}>保存</button></p>
                </fieldset>
              </form>
            </section>
            <section id={id + '-authenticator'} aria-labelledby={id + '-authenticator-heading'}
              hidden={category !== 'authenticator'} ref={authenticatorPanel}>
              <h3 id={id + '-authenticator-heading'} ref={category === 'authenticator' ? activeHeading : undefined}
                tabIndex={-1}>{categoryLabels.authenticator}</h3>
              {flowId === undefined ? <>
                <p>登録済みの認証器で本人確認を行ってください。</p>
                <AuthenticateForm capabilities={capabilities} busy={busy || category !== 'authenticator'}
                  run={run} login={false} submitLabel="再認証" authenticate={verify} />
              </> : <>
                <CreateAuthenticatorForm key={flowId} capabilities={capabilities} busy={busy || category !== 'authenticator'}
                  run={run} submitLabel="新しい認証器を追加" create={authenticator => add(flowId, authenticator)} />
                <button type="button" disabled={busy} onClick={restartAuthenticator}>再認証からやり直す</button>
              </>}
            </section>
            <section id={id + '-externalApi'} aria-labelledby={id + '-externalApi-heading'} hidden={category !== 'externalApi'}>
              <h3 id={id + '-externalApi-heading'} ref={category === 'externalApi' ? activeHeading : undefined}
                tabIndex={-1}>{categoryLabels.externalApi}</h3>
              {category === 'externalApi' && <ApiTokenOptions busy={busy} run={run} />}
            </section>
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
