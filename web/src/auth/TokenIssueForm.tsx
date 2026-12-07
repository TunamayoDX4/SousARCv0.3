import { useRef, useState, useLayoutEffect, type FormEvent } from 'react'
import { readerRoutes } from '../reader/api.ts'
import type { Workshop } from '../reader/types.ts'
import { useResource } from '../reader/useResource.ts'
import { post, type ApiToken, type ApiTokenTarget, type IssuedApiToken } from './api.ts'
import { TargetName } from './GrantDetails.tsx'

export function TokenIssueForm({ id, source, busy, workshops, catalogPhase, retryCatalog, bookTitles, run, onIssued }: {
  id: string
  source?: ApiToken
  busy: boolean
  workshops: Workshop[]
  catalogPhase: 'loading' | 'idle' | 'ready' | 'error' | 'missing'
  retryCatalog: () => void
  bookTitles: ReadonlyMap<string, string | undefined>
  run: (operation: (signal: AbortSignal) => Promise<void>) => void
  onIssued: (issued: IssuedApiToken) => void
}) {
  const nameInput = useRef<HTMLInputElement>(null)
  const [name, setName] = useState(source?.name ?? '')
  const [kind, setKind] = useState<ApiTokenTarget['kind']>(source?.target.kind ?? 'book')
  const [workshop, setWorkshop] = useState(source?.target.kind === 'workshop' ? source.target.key : '')
  const [book, setBook] = useState('')
  const [reuseTarget, setReuseTarget] = useState(!!source)
  const [read, setRead] = useState(source?.read ?? true)
  const [write, setWrite] = useState(source?.write ?? false)
  const selectedWorkshop = workshops.find(entry => entry.key === workshop)
  const tree = useResource('tree', !reuseTarget && kind === 'book' && selectedWorkshop ? readerRoutes.tree(selectedWorkshop.key) : null)
  const books = tree.result.phase === 'ready' ? tree.result.value.entries.filter(entry => entry.kind === 'book') : []
  const targetKey = kind === 'workshop' ? selectedWorkshop?.key : books.find(entry => entry.key === book)?.key
  const target = source && reuseTarget ? source.target : targetKey ? { kind, key: targetKey } : undefined

  useLayoutEffect(() => { nameInput.current?.focus() }, [source])

  function issue(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const tokenName = name.trim()
    if (busy || !tokenName || !target || (!read && !write)) return
    run(async signal => {
      const result = await post('/api-tokens', {
        name: tokenName, target, read, write, ...(source && { replaces_id: source.id }),
      }, { signal })
      if (signal.aborted) return
      setName('')
      onIssued(result)
    })
  }

  return <form onSubmit={issue}>
    <fieldset disabled={busy}>
      <legend>{source ? 'トークンの再発行' : '個人用アクセストークン（PAT）の新規発行'}</legend>
      {source && <p>再発行元 {source.name}（{source.id}）。元のトークンは失効操作または期限まで有効です。</p>}
      <p><label>トークン名 <input ref={nameInput} value={name} required autoComplete="off"
        onChange={event => setName(event.currentTarget.value)} /></label></p>
      {source && reuseTarget ? <p>対象 <TargetName target={source.target} workshops={workshops} bookTitles={bookTitles} />
        {' '}<button type="button" onClick={() => setReuseTarget(false)}>対象を変更</button></p> : <>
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
        {catalogPhase === 'loading' && <p role="status">Workshop を読み込んでいます。</p>}
        {catalogPhase === 'ready' && !workshops.length && <p>選択できる Workshop がありません。</p>}
        {(catalogPhase === 'error' || catalogPhase === 'missing') &&
          <p role="alert">Workshop を取得できませんでした。 <button type="button" onClick={retryCatalog}>再取得</button></p>}
        {tree.result.phase === 'loading' && <p role="status">Book を読み込んでいます。</p>}
        {tree.result.phase === 'ready' && !books.length && <p>この Workshop に選択できる Book がありません。</p>}
        {(tree.result.phase === 'error' || tree.result.phase === 'missing') &&
          <p role="alert">Book を取得できませんでした。 <button type="button" onClick={tree.retry}>再取得</button></p>}
        {source && <button type="button" onClick={() => setReuseTarget(true)}>再発行元の対象に戻す</button>}
      </>}
      <fieldset className="external-api-permissions">
        <legend>権限</legend>
        <label><input type="checkbox" checked={read} onChange={event => setRead(event.currentTarget.checked)} /> 読み取り</label>
        <label><input type="checkbox" checked={write} onChange={event => setWrite(event.currentTarget.checked)} /> 書き込み</label>
      </fieldset>
      <p>有効期限は発行から30日です。</p>
      <button disabled={!name.trim() || !target || (!read && !write)}>{source ? 'トークンを再発行' : 'トークンを発行'}</button>
    </fieldset>
  </form>
}
