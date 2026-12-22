import { useEffect, useState, type ReactNode } from 'react'
import { readerRoutes } from '../reader/api.ts'
import type { Workshop } from '../reader/types.ts'
import { readResource } from '../reader/useResource.ts'
import { AuthError, getIntegration, type ApiTokenTarget, type Integration, type IntegrationKind } from './api.ts'

const expiryFormat = new Intl.DateTimeFormat('ja-JP', { dateStyle: 'medium', timeStyle: 'short' })

export function Expiry({ seconds }: { seconds: number }) {
  const date = new Date(seconds * 1000)
  return <time dateTime={date.toISOString()}>{expiryFormat.format(date)}</time>
}

export function useBookTitles(items?: ReadonlyArray<{ target: ApiTokenTarget }>) {
  const [titles, setTitles] = useState<ReadonlyMap<string, string | undefined>>(() => new Map())
  const keys = [...new Set(items?.flatMap(({ target }) => target.kind === 'book' ? [target.key] : []))].sort().join(',')
  useEffect(() => {
    if (!keys) return
    const controller = new AbortController()
    const { signal } = controller
    void Promise.all(keys.split(',').map(async key => {
      const header = await readResource('documentHeader', readerRoutes.documentHeader(key), signal).catch(() => undefined)
      return [key, header?.entry.title] as const
    })).then(entries => {
      if (!signal.aborted) setTitles(new Map(entries))
    })
    return () => controller.abort()
  }, [keys])
  return titles
}

export function TargetName({ target, workshops, bookTitles }: {
  target: ApiTokenTarget
  workshops: Workshop[]
  bookTitles: ReadonlyMap<string, string | undefined>
}) {
  const title = target.kind === 'book'
    ? bookTitles.get(target.key)
    : workshops.find(workshop => workshop.key === target.key)?.title
  return <>{target.kind === 'book' ? 'Book' : 'Workshop'} · {title ?? target.key}</>
}

export const integrationKinds = {
  pat: '個人用アクセストークン（PAT）',
  oauth: 'OAuth接続',
  mcp_delegation: '検索専用の短期MCP委任',
}

export function permissions(grant: Pick<Integration, 'read' | 'write' | 'sessions' | 'images' | 'batch_export'>,
  batchExportEnabled: boolean | undefined) {
  const batch = batchExportEnabled === undefined ? '一括出力（サーバー設定未確認）'
    : batchExportEnabled ? '一括出力' : '一括出力（サーバーで無効）'
  return [grant.read && '読み取り', grant.write && '書き込み', grant.sessions && '閲覧セッション',
    grant.images && '画像（原本・縮小版）', grant.batch_export && batch].filter(Boolean).join('・') || '権限なし'
}

function fragmentId(kind: IntegrationKind, id: string) {
  return 'settings-detail-' + kind + '-' + id
}

export function DetailLink({ kind, grantId, open, children, label, busy }: {
  kind: IntegrationKind
  grantId: string
  open: (id: string) => void
  children: ReactNode
  label?: string
  busy: boolean
}) {
  return <a href={'#' + fragmentId(kind, grantId)} aria-label={label} aria-disabled={busy || undefined}
    onClick={event => {
      event.preventDefault()
      if (!busy) open(grantId)
    }}>{children}</a>
}

export function GrantDetails({ kind, grantId, workshops, batchExportEnabled, openPat, busy = false, children }: {
  kind: IntegrationKind
  grantId: string
  workshops: Workshop[]
  batchExportEnabled?: boolean
  openPat?: (id: string) => void
  busy?: boolean
  children?: (grant: Integration) => ReactNode
}) {
  const [attempt, setAttempt] = useState(0)
  const [result, setResult] = useState<Integration | 'missing' | 'error'>()
  const titles = useBookTitles(typeof result === 'object' ? [result] : undefined)

  useEffect(() => {
    const controller = new AbortController()
    void getIntegration({ kind, id: grantId }, controller.signal).then(
      grant => { if (!controller.signal.aborted) setResult(grant) },
      error => {
        if (!controller.signal.aborted) setResult(error instanceof AuthError && error.code === 'not_found' ? 'missing' : 'error')
      },
    )
    return () => controller.abort()
  }, [kind, grantId, attempt])

  if (!result) return <p role="status">詳細を取得しています。</p>
  if (typeof result === 'string') return <p role="alert">
    {result === 'missing' ? 'このトークン・連携は見つかりません。' : '詳細を取得できませんでした。'}
    {' '}<button type="button" onClick={() => { setResult(undefined); setAttempt(value => value + 1) }}>詳細を再取得</button>
  </p>
  return <div className="grant-details" id={fragmentId(kind, grantId)}>
    <strong>{result.name}</strong>
    <dl>
      <dt>種類</dt><dd>{integrationKinds[result.kind]}</dd>
      <dt>ID</dt><dd><code>{result.id}</code></dd>
      <dt>対象</dt><dd><TargetName target={result.target} workshops={workshops} bookTitles={titles} /></dd>
      <dt>権限</dt><dd>{permissions(result, batchExportEnabled)}</dd>
      <dt>有効期限</dt><dd><Expiry seconds={result.expires_at} />{result.expires_at * 1000 <= Date.now() && '（期限切れ）'}</dd>
      {result.kind === 'oauth' && <>
        <dt>クライアントID</dt><dd>{result.client_id}</dd>
        <dt>リソース</dt><dd>{result.resource}</dd>
        {result.batch_export && <><dt>一括出力の同意</dt><dd>documents:read と documents:batch-read</dd></>}
        {result.images && <><dt>画像の取得</dt><dd>images:read で対象文書の画像の原本と縮小版を取得できます。</dd></>}
      </>}
      {result.replaces_id && <><dt>再発行元ID</dt><dd>{openPat
        ? <DetailLink kind="pat" grantId={result.replaces_id} open={openPat} busy={busy}>{result.replaces_id}</DetailLink>
        : result.replaces_id}</dd></>}
    </dl>
    {children?.(result)}
  </div>
}
