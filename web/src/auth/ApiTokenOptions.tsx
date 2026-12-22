import { useEffect, useLayoutEffect, useRef, useState, type ComponentProps } from 'react'
import { readerRoutes } from '../reader/api.ts'
import { useResource } from '../reader/useResource.ts'
import {
  AuthError, getIntegration, listApiTokens, revokeApiToken, setApiTokenBatchExport,
  type ApiToken, type ApiTokenPage, type IssuedApiToken, type VerifierProtocol,
} from './api.ts'
import { DetailLink, Expiry, GrantDetails, permissions, TargetName, useBookTitles } from './GrantDetails.tsx'
import { headingId, scrollToHeading, SettingsHeading } from './SettingsNavigation.tsx'
import { TokenIssueForm } from './TokenIssueForm.tsx'
import type { ExternalApiVerifier } from './ExternalApiVerifier.tsx'

type Props = {
  id: string
  batchExportEnabled?: boolean
  protocols: readonly VerifierProtocol[]
  patId?: string
  openPat: (id: string) => void
  clearPat: () => void
  openVerifier: () => void
  busy: boolean
  run: (operation: (signal: AbortSignal) => Promise<void>) => void
}

export function ApiTokenOptions({ id, busy, run, protocols, batchExportEnabled, patId, openPat, clearPat, openVerifier }: Props) {
  const [form, setForm] = useState<{ source?: ApiToken }>()
  const [retired, setRetired] = useState(() => new Set<string>())
  const receipt = useRef<HTMLDivElement>(null)
  const [issued, setIssued] = useState<IssuedApiToken>()
  const [bearer, setBearer] = useState<{ value: string; issuedId?: string }>({ value: '' })
  const [notice, setNotice] = useState('')
  const [attempt, setAttempt] = useState(0)
  const [cursors, setCursors] = useState<string[]>([])
  const cursor = cursors.at(-1)
  const [list, setList] = useState<{ cursor?: string; attempt: number; page?: ApiTokenPage; stale?: boolean }>()
  const current = list?.attempt === attempt && list.cursor === cursor ? list : undefined
  const page = current?.page
  const nextCursor = page?.next_cursor
  const bookTitles = useBookTitles([...(list?.page?.tokens ?? []), ...(form?.source ? [form.source] : [])])
  const catalog = useResource('workshops', readerRoutes.workshops)
  const workshops = catalog.result.phase === 'ready' ? catalog.result.value : []

  useEffect(() => {
    const controller = new AbortController()
    const { signal } = controller
    void listApiTokens(signal, cursor).then(
      page => {
        if (signal.aborted) return
        setList({ cursor, page, attempt })
      },
      error => {
        if (signal.aborted) return
        setList({ cursor, stale: error instanceof AuthError && error.code === 'stale_cursor', attempt })
      },
    )
    return () => controller.abort()
  }, [attempt, cursor])

  useLayoutEffect(() => {
    if (issued) receipt.current?.focus()
  }, [issued])

  function reloadFromFirst() {
    setCursors([])
    setAttempt(attempt => attempt + 1)
  }

  function issuedToken(result: IssuedApiToken) {
    if (form?.source) setBearer({ value: '' })
    setIssued(result)
    setNotice(form?.source ? 'トークンを再発行しました。再発行元のトークンは個別に失効できます。' : 'トークンを発行しました。')
    setForm({})
    reloadFromFirst()
  }

  function forgetToken(id: string) {
    setRetired(previous => new Set(previous).add(id))
    if (patId === id) clearPat()
    if (form?.source?.id === id) setForm(undefined)
    if (issued?.id === id) setIssued(undefined)
    if (bearer.issuedId === id) setBearer({ value: '' })
  }

  function revoke(id: string, known?: ApiToken) {
    if (busy) return
    run(async signal => {
      setNotice('')
      try {
        const token = known ?? await getIntegration({ kind: 'pat', id }, signal)
        if (signal.aborted || !window.confirm(`「${token.name}」を失効しますか？\nID ${id}`)) return
        await revokeApiToken(id, signal)
        if (signal.aborted) return
        setNotice('トークンを失効しました。')
      } catch (error) {
        if (signal.aborted) return
        if (!(error instanceof AuthError && error.code === 'not_found')) throw error
        setNotice('このトークンはすでに失効しています。')
      }
      forgetToken(id)
      setAttempt(attempt => attempt + 1)
    })
  }

  function toggleBatchExport(token: ApiToken) {
    const enabled = !token.batch_export
    if (busy || (enabled && (!token.read || !batchExportEnabled))) return
    run(async signal => {
      setNotice('')
      try {
        await setApiTokenBatchExport(token.id, enabled, signal)
        if (signal.aborted) return
        const message = enabled ? '一括出力を許可しました。' : '一括出力の許可を解除しました。'
        setNotice(message + (protocols.includes('mcp') ? 'MCP で検証する場合はツール一覧を再取得してください。' : ''))
      } catch (error) {
        if (signal.aborted) return
        if (!(error instanceof AuthError && error.code === 'not_found')) throw error
        setNotice('このトークンはすでに失効しているか、期限が切れています。')
        forgetToken(token.id)
      }
      reloadFromFirst()
    })
  }

  async function copy(token: string) {
    try {
      await navigator.clipboard.writeText(token)
      setNotice('トークンをコピーしました。')
    } catch {
      setNotice('コピーできませんでした。表示されたトークンを選択してコピーしてください。')
    }
  }

  return <div className="external-api-options">
    <section aria-labelledby={headingId(id, 'tokens')}>
      <SettingsHeading id={id} target="tokens" level={4} />
      {batchExportEnabled === false && <p>サーバーで一括出力が無効になっています。許可済みのトークンでも一括出力は利用できません。</p>}
      <button type="button" aria-expanded={!!form} aria-controls={id + '-issue'} disabled={busy || !!issued}
        onClick={() => { setNotice(''); setForm(form ? undefined : {}) }}>{form ? '発行フォームを閉じる' : '新規発行'}</button>
      <div id={id + '-issue'} hidden={!form}>
        {form && <TokenIssueForm key={form.source?.id ?? 'new'} id={id} source={form.source} busy={busy || !!issued}
          batchExportEnabled={batchExportEnabled} workshops={workshops} catalogPhase={catalog.result.phase} retryCatalog={catalog.retry}
          bookTitles={bookTitles} run={run} onIssued={issuedToken} />}
      </div>
      {issued && <div ref={receipt} tabIndex={-1} className="external-api-issued" role="group" aria-label="発行したトークン">
        <p>この画面を閉じると、発行したトークンを再表示できません。</p>
        <p><code>{issued.token}</code></p>
        <p>有効期限 <Expiry seconds={issued.expires_at} /></p>
        <div className="external-api-actions">
          <button type="button" disabled={busy} onClick={() => void copy(issued.token)}>コピー</button>
          {protocols.length > 0 && <button type="button" disabled={busy} onClick={() => {
            setBearer({ value: issued.token, issuedId: issued.id })
            openVerifier()
          }}>検証に使う</button>}
          <DetailLink kind="pat" grantId={issued.id} busy={busy} open={openPat}>発行したトークンの設定を開く</DetailLink>
          <button type="button" disabled={busy} onClick={() => {
            setIssued(undefined)
            setNotice('')
            document.getElementById(headingId(id, 'tokens'))?.focus()
          }}>表示を閉じる</button>
        </div>
      </div>}
      {!current ? <p role="status">トークン一覧を取得しています。</p> : current.stale
        ? <p role="alert">新しいトークンが発行されました。 <button type="button" disabled={busy} onClick={reloadFromFirst}>最初のページを再取得</button></p>
        : !page ? <p role="alert">トークン一覧を取得できませんでした。 <button type="button" disabled={busy} onClick={() => setAttempt(attempt => attempt + 1)}>再取得</button></p>
          : !page.tokens.length && <p>{cursor || nextCursor ? 'このページに表示できるトークンはありません。' : '発行済みのトークンはありません。'}</p>}
      {page && page.tokens.length > 0 && <ul className="external-api-tokens">
        {page.tokens.map(token => {
          const expired = token.expires_at * 1000 <= Date.now()
          return <li key={token.id}>
            <strong>{token.name}</strong>
            <p>ID <code>{token.id}</code></p>
            {token.replaces_id && <p>再発行元ID <DetailLink kind="pat" grantId={token.replaces_id} busy={busy} open={openPat}>
              {token.replaces_id}</DetailLink></p>}
            <p><TargetName target={token.target} workshops={workshops} bookTitles={bookTitles} /></p>
            <p>{permissions(token, batchExportEnabled)}</p>
            <p>有効期限 <Expiry seconds={token.expires_at} />{expired && '（期限切れ）'}</p>
            <div className="external-api-actions">
              <DetailLink kind="pat" grantId={token.id} busy={busy} open={openPat} label={token.name + 'の設定を開く'}>設定を開く</DetailLink>
              <button type="button" disabled={busy} aria-label={`${token.name}を失効`}
                onClick={() => revoke(token.id, token)}>失効</button>
            </div>
          </li>
        })}
      </ul>}
      {(cursor || nextCursor) && !current?.stale && <nav aria-label="トークン一覧のページ">
        <p aria-live="polite">{cursors.length + 1} ページ目</p>
        <div className="external-api-actions">
          <button type="button" disabled={busy || !current || !cursor}
            onClick={() => setCursors(previous => previous.slice(0, -1))}>前のページ</button>
          <button type="button" disabled={busy || !nextCursor}
            onClick={() => { if (nextCursor) setCursors(previous => [...previous, nextCursor]) }}>次のページ</button>
        </div>
      </nav>}
      <section className="token-permissions" aria-labelledby={headingId(id, 'permissions')}>
        <SettingsHeading id={id} target="permissions" level={5} />
        {patId ? <GrantDetails key={patId + ':' + attempt} kind="pat" grantId={patId} workshops={workshops}
          batchExportEnabled={batchExportEnabled} openPat={openPat} busy={busy}>{token =>
          <>
            <p>{!token.read ? '一括出力には読み取り権限が必要です。'
              : batchExportEnabled === false ? 'サーバー設定が無効のため、一括出力は利用できません。'
              : batchExportEnabled === undefined ? '一括出力のサーバー設定を確認できていません。'
              : '一括出力の許可はトークンを再発行せずに変更できます。'}</p>
            <div className="external-api-actions">
              <button type="button" disabled={busy || token.expires_at * 1000 <= Date.now() || !token.read
                || (!token.batch_export && !batchExportEnabled)} onClick={() => toggleBatchExport(token)}>
                {token.batch_export ? '一括出力の許可を解除' : '一括出力を許可'}
              </button>
              <button type="button" disabled={busy || !!issued} onClick={() => { setNotice(''); setForm({ source: token }) }}>同じ条件で再発行</button>
              <button type="button" disabled={busy} onClick={() => revoke(token.id, token)}>このトークンを失効</button>
              {token.replaces_id && (retired.has(token.replaces_id) ? <p>旧トークンは失効済みです。</p>
                : <button type="button" disabled={busy} onClick={() => revoke(token.replaces_id!)}>旧トークンを失効</button>)}
            </div>
          </>
        }</GrantDetails> : <p>発行済APIトークン一覧からトークンを選択してください。</p>}
      </section>
    </section>
    {notice && <p role="status">{notice}</p>}
    {protocols.length > 0 && <section aria-labelledby={headingId(id, 'verifier')}>
      <SettingsHeading id={id} target="verifier" level={4} />
      <VerifierPanel id={id} protocols={protocols} bearer={bearer.value} setBearer={value => setBearer({ value })} disabled={busy} />
    </section>}
  </div>
}

function VerifierPanel({ id, ...props }: { id: string } & ComponentProps<typeof ExternalApiVerifier>) {
  const [Verifier, setVerifier] = useState<typeof ExternalApiVerifier | 'failed'>()
  useEffect(() => {
    if (Verifier) return
    let current = true
    async function load() {
      try {
        const module = await import('./ExternalApiVerifier.tsx')
        if (current) setVerifier(() => module.ExternalApiVerifier)
      } catch {
        if (current) setVerifier('failed')
      }
    }
    void load()
    return () => { current = false }
  }, [Verifier])

  // The shorter loading message can limit scrolling until the form is mounted.
  useLayoutEffect(() => {
    const heading = document.getElementById(headingId(id, 'verifier'))
    if (Verifier && heading && heading === document.activeElement) scrollToHeading(heading)
  }, [id, Verifier])

  if (!Verifier) return <p role="status">API検証を読み込み中…</p>
  if (Verifier === 'failed') return <p role="alert">API検証を読み込めませんでした。
    <button type="button" disabled={props.disabled} onClick={() => {
      document.getElementById(headingId(id, 'verifier'))?.focus({ preventScroll: true })
      setVerifier(undefined)
    }}>再試行</button>
  </p>
  return <Verifier {...props} />
}
