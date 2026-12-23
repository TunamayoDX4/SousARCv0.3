import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { readerRoutes } from '../reader/api.ts'
import { useResource } from '../reader/useResource.ts'
import { AuthError, listIntegrations, post, type Integration, type IntegrationPage, type IntegrationRef, type RevokeIntegrations } from './api.ts'
import { DetailLink, Expiry, GrantDetails, integrationKinds, permissions, TargetName, useBookTitles } from './GrantDetails.tsx'
import { headingId, SettingsHeading } from './SettingsNavigation.tsx'

function refKey(ref: IntegrationRef) {
  return ref.kind + '/' + ref.id
}

export function IntegrationOptions({ id, busy, run, openPat, batchExportEnabled }: {
  id: string
  busy: boolean
  batchExportEnabled?: boolean
  run: (operation: (signal: AbortSignal) => Promise<void>) => void
  openPat: (id: string) => void
}) {
  const [attempt, setAttempt] = useState(0)
  const [cursors, setCursors] = useState<string[]>([])
  const cursor = cursors.at(-1)
  const [result, setResult] = useState<{ attempt: number; cursor?: string; page?: IntegrationPage; stale: boolean }>()
  const current = result?.attempt === attempt && result.cursor === cursor ? result : undefined
  const page = current?.page
  const [selected, setSelected] = useState(() => new Map<string, IntegrationRef>())
  const [detail, setDetail] = useState<IntegrationRef>()
  const [notice, setNotice] = useState('')
  const detailHeading = useRef<HTMLHeadingElement>(null)
  const titles = useBookTitles(page?.items)
  const catalog = useResource('workshops', readerRoutes.workshops)
  const workshops = catalog.result.phase === 'ready' ? catalog.result.value : []

  useEffect(() => {
    const controller = new AbortController()
    void listIntegrations(controller.signal, cursor).then(
      page => { if (!controller.signal.aborted) setResult({ attempt, cursor, page, stale: false }) },
      error => {
        if (!controller.signal.aborted) setResult({ attempt, cursor, stale: error instanceof AuthError && error.code === 'stale_cursor' })
      },
    )
    return () => controller.abort()
  }, [attempt, cursor])

  useLayoutEffect(() => {
    if (detail) detailHeading.current?.focus()
  }, [detail])

  function refresh() {
    setCursors([])
    setSelected(new Map())
    setDetail(undefined)
    setAttempt(value => value + 1)
  }

  function toggle(ref: IntegrationRef) {
    setSelected(previous => {
      const next = new Map(previous)
      const key = refKey(ref)
      if (next.has(key)) next.delete(key)
      else next.set(key, { kind: ref.kind, id: ref.id })
      return next
    })
  }

  function revoke(request: RevokeIntegrations, message: string) {
    if (!page || busy || !window.confirm(message)) return
    run(async signal => {
      setNotice('')
      try {
        const { revoked } = await post('/integrations/revoke', request, { signal })
        if (signal.aborted) return
        setNotice(revoked ? revoked + '件の連携を失効しました。' : '対象の連携はすでに終了しています。')
        refresh()
      } catch (error) {
        if (signal.aborted) return
        if (error instanceof AuthError && error.code === 'stale_cursor') setResult({ attempt, cursor, stale: true })
        else if (error instanceof AuthError && error.code === 'not_found') {
          setNotice('対象の連携はすでに終了しています。')
          refresh()
        } else throw error
      }
    })
  }

  function disconnect(grant: Integration) {
    const message = [
      `「${grant.name}」との接続を解除しますか？`,
      integrationKinds[grant.kind], grant.resource, grant.target.key, permissions(grant, batchExportEnabled), grant.id,
    ].filter(Boolean).join('\n')
    revoke({ items: [{ kind: grant.kind, id: grant.id }] }, message)
  }

  return <section className="external-api-options" aria-labelledby={headingId(id, 'integrations')}>
    <SettingsHeading id={id} target="integrations" level={4} />
    {!current ? <p role="status">連携一覧を取得しています。</p>
      : current.stale ? <p role="alert">連携一覧が更新されました。件数を確認し直してください。
        {' '}<button type="button" disabled={busy} onClick={refresh}>最初のページを再取得</button></p>
      : !page ? <p role="alert">連携一覧を取得できませんでした。
        {' '}<button type="button" disabled={busy} onClick={() => setAttempt(value => value + 1)}>再取得</button></p>
      : !page.items.length && <p>{page.total ? 'このページに表示できる連携はありません。' : '有効なトークン・連携はありません。'}</p>}
    <p aria-live="polite">選択中 {selected.size}件{page && ' ／ 全' + page.total + '件'}</p>
    {page && <>
      <div className="external-api-actions">
        <button type="button" disabled={busy || !selected.size}
          onClick={() => revoke({ items: [...selected.values()] }, '選択した' + selected.size + '件の連携を失効しますか？')}>選択した連携を失効</button>
        <button type="button" disabled={busy || !page.total}
          onClick={() => revoke({ all: true, revision: page.revision }, '全ページの有効な連携' + page.total + '件をすべて失効しますか？')}>すべての連携を失効</button>
      </div>
      <ul className="external-api-tokens">
        {page.items.map(grant => <li key={refKey(grant)}>
          <label><input type="checkbox" checked={selected.has(refKey(grant))} disabled={busy}
            onChange={() => toggle(grant)} /> {grant.name}</label>
          <p>{integrationKinds[grant.kind]}</p>
          {grant.kind === 'oauth' && grant.resource && <p>
            {grant.resource.endsWith('/api/v1/mcp') ? 'MCP' : 'HTTP'} リソース {grant.resource}
          </p>}
          <p><TargetName target={grant.target} workshops={workshops} bookTitles={titles} /></p>
          <p>{permissions(grant, batchExportEnabled)}</p>
          <p>有効期限 <Expiry seconds={grant.expires_at} /></p>
          <DetailLink kind={grant.kind} grantId={grant.id} busy={busy} label={grant.name + 'の設定を開く'}
            open={grant.kind === 'pat' ? openPat : id => setDetail({ kind: grant.kind, id })}>設定を開く</DetailLink>
        </li>)}
      </ul>
      {(cursor || page.next_cursor) && <nav aria-label="連携一覧のページ">
        <button type="button" disabled={busy || !cursor} onClick={() => setCursors(previous => previous.slice(0, -1))}>前のページ</button>
        <button type="button" disabled={busy || !page.next_cursor} onClick={() => {
          if (page.next_cursor) setCursors([...cursors, page.next_cursor])
        }}>次のページ</button>
      </nav>}
    </>}
    {detail && <section aria-labelledby={id + '-integration-detail'}>
      <h5 id={id + '-integration-detail'} ref={detailHeading} tabIndex={-1}>{integrationKinds[detail.kind]}の詳細</h5>
      <GrantDetails key={refKey(detail)} kind={detail.kind} grantId={detail.id} workshops={workshops} batchExportEnabled={batchExportEnabled}>{grant =>
        <button type="button" disabled={busy || !page} onClick={() => disconnect(grant)}>接続を解除</button>
      }</GrantDetails>
    </section>}
    {notice && <p role="status">{notice}</p>}
  </section>
}
