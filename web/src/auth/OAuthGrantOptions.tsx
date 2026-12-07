import { useEffect, useId, useState } from 'react'
import type { Workshop } from '../reader/types.ts'
import { AuthError, listOAuthGrants, revokeOAuthGrant, type OAuthGrant } from './api.ts'
import { Expiry, TargetName, useBookTitles } from './GrantDetails.tsx'

type Props = {
  busy: boolean
  run: (operation: (signal: AbortSignal) => Promise<void>) => void
  workshops: Workshop[]
}

function permissions(grant: OAuthGrant) {
  return [grant.read && '読み取り', grant.write && '書き込み'].filter(Boolean).join('・')
}

export function OAuthGrantOptions({ busy, run, workshops }: Props) {
  const heading = useId()
  const [attempt, setAttempt] = useState(0)
  const [pages, setPages] = useState<string[]>([])
  const cursor = pages.at(-1)
  const [list, setList] = useState<{ attempt: number; cursor?: string; grants?: OAuthGrant[]; next_cursor?: string | null }>()
  const [notice, setNotice] = useState('')
  const bookTitles = useBookTitles(list?.grants)
  const loading = list?.attempt !== attempt || list?.cursor !== cursor

  useEffect(() => {
    const controller = new AbortController()
    const { signal } = controller
    void listOAuthGrants(signal, cursor).then(
      page => { if (!signal.aborted) setList({ attempt, cursor, ...page }) },
      () => { if (!signal.aborted) setList({ attempt, cursor }) },
    )
    return () => controller.abort()
  }, [attempt, cursor])

  function disconnect(grant: OAuthGrant) {
    if (busy || loading) return
    const confirmMessage = [
      `${grant.client_id} との接続を解除しますか？`,
      `${grant.target.kind === 'book' ? 'Book' : 'Workshop'} · ${grant.target.key}`,
      grant.resource,
      permissions(grant),
    ].join('\n')
    if (!window.confirm(confirmMessage)) return
    run(async signal => {
      setNotice('')
      let message = '接続を解除しました。'
      try {
        await revokeOAuthGrant(grant.id, signal)
      } catch (error) {
        if (!(error instanceof AuthError && error.code === 'not_found')) throw error
        message = 'この接続はすでに終了しています。'
      }
      if (signal.aborted) return
      setNotice(message)
      setPages([])
      setAttempt(value => value + 1)
    })
  }

  return <section aria-labelledby={heading}>
    <h4 id={heading}>OAuth クライアントの接続</h4>
    {loading ? <p role="status">接続一覧を取得しています。</p>
      : !list?.grants ? <p role="alert">接続一覧を取得できませんでした。 <button type="button" disabled={busy}
        onClick={() => setAttempt(value => value + 1)}>再取得</button></p>
      : list.grants.length === 0 ? <p>{cursor || list.next_cursor ? 'このページに有効な接続はありません。' : '接続中の OAuth クライアントはありません。'}</p>
      : <ul className="external-api-tokens">
        {list.grants.map(grant => {
          const details = heading + '-' + grant.id
          return <li key={grant.id}>
            <strong id={details + '-client'}>{grant.client_id}</strong>
            <div id={details}>
              <p id={details + '-target'}><TargetName target={grant.target} workshops={workshops} bookTitles={bookTitles} /></p>
              <p>リソース {grant.resource}</p>
              <p>{permissions(grant)}</p>
              <p>有効期限 <Expiry seconds={grant.expires_at} /></p>
            </div>
            <button type="button" id={details + '-action'} disabled={busy}
              aria-labelledby={details + '-action ' + details + '-client ' + details + '-target'} aria-describedby={details}
              onClick={() => disconnect(grant)}>接続を解除</button>
          </li>
        })}
      </ul>}
    {!loading && (cursor || list?.next_cursor) && <nav aria-label="OAuth 接続一覧のページ">
      <button type="button" disabled={busy || !cursor} onClick={() => setPages(p => p.slice(0, -1))}>前のページ</button>
      <button type="button" disabled={busy || !list?.next_cursor}
        onClick={() => { if (list?.next_cursor) setPages(p => [...p, list.next_cursor!]) }}>次のページ</button>
    </nav>}
    {notice && <p role="status">{notice}</p>}
  </section>
}
