import { useEffect, useId, useState, type FormEvent } from 'react'
import { readerRoutes } from '../reader/api.ts'
import { useResource } from '../reader/useResource.ts'
import { AuthError, listApiTokens, post, revokeApiToken, type ApiToken, type ApiTokenPage, type ApiTokenTarget, type IssuedApiToken } from './api.ts'
import { Expiry, TargetName, useBookTitles } from './GrantDetails.tsx'
import { OAuthGrantOptions } from './OAuthGrantOptions.tsx'
import { ExternalApiVerifier } from './ExternalApiVerifier.tsx'

type Props = {
  busy: boolean
  run: (operation: (signal: AbortSignal) => Promise<void>) => void
}

export function ApiTokenOptions({ busy, run }: Props) {
  const id = useId()
  const [name, setName] = useState('')
  const [kind, setKind] = useState<ApiTokenTarget['kind']>('book')
  const [workshop, setWorkshop] = useState('')
  const [book, setBook] = useState('')
  const [read, setRead] = useState(true)
  const [write, setWrite] = useState(false)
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
  const bookTitles = useBookTitles(list?.page?.tokens)
  const catalog = useResource('workshops', readerRoutes.workshops)
  const workshops = catalog.result.phase === 'ready' ? catalog.result.value : []
  const selectedWorkshop = workshops.find(entry => entry.key === workshop)
  const tree = useResource('tree', kind === 'book' && selectedWorkshop ? readerRoutes.tree(selectedWorkshop.key) : null)
  const books = tree.result.phase === 'ready' ? tree.result.value.entries.filter(entry => entry.kind === 'book') : []
  const targetKey = kind === 'workshop' ? selectedWorkshop?.key : books.find(entry => entry.key === book)?.key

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

  function reloadFromFirst() {
    setCursors([])
    setAttempt(attempt => attempt + 1)
  }

  function issue(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const tokenName = name.trim()
    if (busy || issued || !tokenName || !targetKey || (!read && !write)) return
    run(async signal => {
      setNotice('')
      const result = await post('/api-tokens', { name: tokenName, target: { kind, key: targetKey }, read, write }, { signal })
      if (signal.aborted) return
      setIssued(result)
      setNotice('トークンを発行しました。')
      setName('')
      reloadFromFirst()
    })
  }

  function revoke(token: ApiToken) {
    if (busy || !window.confirm(`「${token.name}」を失効しますか？`)) return
    run(async signal => {
      setNotice('')
      await revokeApiToken(token.id, signal)
      if (signal.aborted) return
      if (issued?.id === token.id) setIssued(undefined)
      if (bearer.issuedId === token.id) setBearer({ value: '' })
      setNotice('トークンを失効しました。')
      setAttempt(attempt => attempt + 1)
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
    <h4>個人用アクセストークン（PAT）</h4>
    <form onSubmit={issue}>
      <fieldset disabled={busy || !!issued}>
        <p><label>トークン名 <input value={name} required autoComplete="off" onChange={event => setName(event.currentTarget.value)} /></label></p>
        <p className="external-api-field"><label htmlFor={id + '-kind'}>対象の種類</label>
          <select id={id + '-kind'} value={kind} onChange={event => setKind(event.currentTarget.value === 'book' ? 'book' : 'workshop')}>
          <option value="book">Book</option>
          <option value="workshop">Workshop</option>
        </select></p>
        <p className="external-api-field"><label htmlFor={id + '-workshop'}>Workshop</label>
          <select id={id + '-workshop'} value={workshop} required onChange={event => { setWorkshop(event.currentTarget.value); setBook('') }}>
          <option value="">選択してください</option>
          {workshops.map(entry => <option key={entry.key} value={entry.key}>{entry.title}（{entry.id}）</option>)}
        </select></p>
        {kind === 'book' && <p className="external-api-field"><label htmlFor={id + '-book'}>Book</label>
          <select id={id + '-book'} value={book} required disabled={!books.length} onChange={event => setBook(event.currentTarget.value)}>
          <option value="">選択してください</option>
          {books.map(entry => <option key={entry.key} value={entry.key}>{entry.title}{entry.id && `（${entry.id}）`}</option>)}
        </select></p>}
        {catalog.result.phase === 'loading' && <p role="status">Workshop を読み込んでいます。</p>}
        {catalog.result.phase === 'ready' && !workshops.length && <p>選択できる Workshop がありません。</p>}
        {(catalog.result.phase === 'error' || catalog.result.phase === 'missing') &&
          <p role="alert">Workshop を取得できませんでした。 <button type="button" onClick={catalog.retry}>再取得</button></p>}
        {tree.result.phase === 'loading' && <p role="status">Book を読み込んでいます。</p>}
        {tree.result.phase === 'ready' && !books.length && <p>この Workshop に選択できる Book がありません。</p>}
        {(tree.result.phase === 'error' || tree.result.phase === 'missing') &&
          <p role="alert">Book を取得できませんでした。 <button type="button" onClick={tree.retry}>再取得</button></p>}
        <fieldset className="external-api-permissions">
          <legend>権限</legend>
          <label><input type="checkbox" checked={read} onChange={event => setRead(event.currentTarget.checked)} /> 読み取り</label>
          <label><input type="checkbox" checked={write} onChange={event => setWrite(event.currentTarget.checked)} /> 書き込み</label>
        </fieldset>
        <p>有効期限は発行から30日です。</p>
        <button disabled={!name.trim() || !targetKey || (!read && !write)}>トークンを発行</button>
      </fieldset>
    </form>
    {issued && <div className="external-api-issued" role="group" aria-label="発行したトークン">
      <p>この画面を閉じると、発行したトークンを再表示できません。</p>
      <p><code>{issued.token}</code></p>
      <p>有効期限 <Expiry seconds={issued.expires_at} /></p>
      <div className="external-api-actions">
        <button type="button" disabled={busy} onClick={() => void copy(issued.token)}>コピー</button>
        <button type="button" disabled={busy} onClick={() => setBearer({ value: issued.token, issuedId: issued.id })}>検証に使う</button>
        <button type="button" disabled={busy} onClick={() => { setIssued(undefined); setNotice('') }}>表示を閉じる</button>
      </div>
    </div>}
    <div>
      <h4>発行済みトークン</h4>
      {!current ? <p role="status">トークン一覧を取得しています。</p> : current.stale
        ? <p role="alert">新しいトークンが発行されました。 <button type="button" disabled={busy} onClick={reloadFromFirst}>最初のページを再取得</button></p>
        : !page ? <p role="alert">トークン一覧を取得できませんでした。 <button type="button" disabled={busy} onClick={() => setAttempt(attempt => attempt + 1)}>再取得</button></p>
          : !page.tokens.length && <p>{cursor || nextCursor ? 'このページに表示できるトークンはありません。' : '発行済みのトークンはありません。'}</p>}
      {page && page.tokens.length > 0 && <ul className="external-api-tokens">
        {page.tokens.map(token => {
          const expired = token.expires_at * 1000 <= Date.now()
          return <li key={token.id}>
            <strong>{token.name}</strong>
            <p><TargetName target={token.target} workshops={workshops} bookTitles={bookTitles} /></p>
            <p>{[token.read && '読み取り', token.write && '書き込み'].filter(Boolean).join('・')}</p>
            <p>有効期限 <Expiry seconds={token.expires_at} />{expired && '（期限切れ）'}</p>
            <button type="button" disabled={busy} aria-label={`${token.name}を失効`}
              onClick={() => revoke(token)}>失効</button>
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
      {notice && <p role="status">{notice}</p>}
    </div>
    <OAuthGrantOptions busy={busy} run={run} workshops={workshops} />
    <ExternalApiVerifier bearer={bearer.value} setBearer={value => setBearer({ value })} disabled={busy} />
  </div>
}
