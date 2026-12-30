import { useId, useRef, useState, type FormEvent } from 'react'
import { WindowWidget } from '../widgets/WindowWidget'
import { fieldNames, kindNames, methodNames, searchProblem, preprocessNames, relationDefaults, relationNames, scopedSettings, searchInput,
  type Search, type SearchDraft, type SearchSettings } from './searchSettings.ts'
import { SearchAnchor } from './SearchAnchor'
import { owningBook } from './documentMenu.ts'
import type { Entry, Tree, Workshop } from './types.ts'
import { useSearchCapabilities } from './useSearchCapabilities.ts'
import './search.css'

const scopes = { book: '現在のBook', workshop: '現在のWorkShop', all: '全WorkShop' } as const

function Choices<T extends string>({ title, names, values, change }: {
  title: string; names: Record<T, string>; values: T[]; change: (values: T[]) => void
}) {
  return <fieldset><legend>{title}</legend><div className="search-choices">
    {(Object.keys(names) as T[]).map(key => <label key={key}><input type="checkbox" checked={values.includes(key)}
      onChange={event => change(event.target.checked ? [...values, key] : values.filter(other => other !== key))} />{names[key]}</label>)}
  </div></fieldset>
}

export function SearchForm({ draft, workshop, workshops, tree, book, ready, change, submit, reset }: {
  draft: SearchDraft; workshop?: Workshop; workshops: Workshop[]; tree?: Tree; book: Entry | null; ready: boolean; change: (next: SearchDraft) => void
  submit: (search: Search) => void; reset: () => void
}) {
  const [open, setOpen] = useState(false)
  const trigger = useRef<HTMLButtonElement>(null)
  const scopeName = useId()
  const helpId = useId()
  const workshopKey = draft.scope === 'all' ? undefined : workshop?.key
  const bookKey = draft.scope === 'book' ? book?.key : undefined
  const scopeReady = ready && (draft.scope === 'all' || !!workshopKey) && (draft.scope !== 'book' || !!bookKey)
  const { available, failed, retry } = useSearchCapabilities(scopeReady, workshopKey, bookKey)
  const settings = available ? scopedSettings(draft.settings, available) : draft.settings
  const inScope = draft.scope === 'all' || (draft.anchor?.workshop === workshopKey && (draft.scope !== 'book' ||
    owningBook(tree?.entries.find(entry => entry.key === draft.anchor?.page) ?? null, tree)?.key === bookKey))
  const anchor = inScope ? draft.anchor : undefined
  const candidate = { query: draft.query.trim(), workshop: workshopKey ?? null, book: bookKey ?? null, settings,
    context: { anchor_page: anchor?.page, weights: draft.weights } }
  let issue = ''
  if (!scopeReady && ready) issue = '利用できる検索範囲を選んでください。'
  else if (draft.query.trim() && available) {
    try { searchInput(candidate) } catch (error) { issue = searchProblem(error) }
  }
  function update(changes: Partial<SearchSettings>) {
    change({ ...draft, settings: { ...draft.settings, ...changes } })
  }
  function weight(name: string, value?: number) {
    const methods = { ...draft.settings.methods }
    if (value === undefined) delete methods[name]
    else methods[name] = value
    update({ methods })
  }
  function run(event: FormEvent) {
    event.preventDefault()
    if (available && !issue && candidate.query) {
      submit(candidate)
      setOpen(false)
    }
  }
  const disabled = !available || !!issue || !draft.query.trim()
  const feedback = failed ? <span role="alert">検索設定を取得できませんでした。 <button type="button" onClick={retry}>再試行</button></span>
    : issue ? <span role="status">{issue}</span> : null
  return <>
    <form className="reader-search" role="search" onSubmit={run} onReset={event => { event.preventDefault(); reset() }}>
      <input type="search" value={draft.query} onChange={event => change({ ...draft, query: event.target.value })}
        aria-label="検索語" placeholder={draft.settings.boolean ? '検索条件式' : 'Search…'} />
      <button type="button" ref={trigger} aria-haspopup="dialog" aria-expanded={open} onClick={() => setOpen(!open)}
        aria-label={'詳細検索（' + scopes[draft.scope] + '）'} title="詳細検索">詳細検索 <small>{draft.scope === 'all' ? '全体' : draft.scope === 'book' ? 'Book' : 'WorkShop'}</small></button>
      <button type="submit" disabled={disabled}>Search</button>
      <button type="reset">Reset</button>
      {!open && feedback && <div className="search-feedback">{feedback}</div>}
    </form>
    {open && <WindowWidget mode="floating" title="詳細検索" className="reader-search-window"
      onClose={() => setOpen(false)} returnFocusRef={trigger}>
      <form onSubmit={run} className="advanced-search">
        <fieldset><legend>検索範囲</legend><div className="search-scopes">
          {(Object.keys(scopes) as SearchDraft['scope'][]).map(scope => <label key={scope}>
            <input type="radio" name={scopeName} checked={scope === draft.scope}
              disabled={(scope === 'book' && !book) || (scope === 'workshop' && !workshop)}
              onChange={() => change({ ...draft, scope, anchor: undefined })} />{scopes[scope]}
            {scope === 'book' && book && <small>{book.title}</small>}
            {scope === 'workshop' && workshop && <small>{workshop.title}</small>}
          </label>)}
        </div></fieldset>
        <label className="search-expression">検索語<input type="search" value={draft.query} aria-describedby={settings.boolean ? helpId : undefined}
          onChange={event => change({ ...draft, query: event.target.value })} /></label>
        <label><input type="checkbox" checked={settings.boolean} onChange={event => update({ boolean: event.target.checked })} />
          条件式を使う（AND / OR / NOT）</label>
        {settings.boolean && <p className="search-help" id={helpId}>例　(交換札 OR 貨幣) AND NOT 廃止。空白を含む語は " " で囲みます。</p>}
        <label><input type="checkbox" checked={settings.resolution === 'resolved'}
          onChange={event => update({ resolution: event.target.checked ? 'resolved' : 'source' })} />参照を展開して検索</label>
        {settings.resolution === 'resolved' && <p className="search-help">サーバーで参照先の内容と関数セルの計算結果を検索します。参照の一致は挿入先の文書に表示します。</p>}
        <Choices title="文書の種類" names={kindNames} values={settings.kinds} change={kinds => update({ kinds })} />
        <Choices title="検索フィールド" names={fieldNames} values={settings.fields} change={fields => update({ fields })} />
        {settings.fields.length === 1 && settings.fields[0] === 'table' && <p className="search-help">表の ID・表示名・説明を検索し、条件を満たす表ごとに結果を表示します。</p>}
        <fieldset><legend>検索方式と重み</legend>
          {!available && !failed && scopeReady && <p role="status">利用できる検索方式を確認中…</p>}
          <div className="search-methods">{Object.entries(methodNames).map(([key, name]) => {
            const supported = available?.methods.includes(key) === true
            const selected = supported && Object.hasOwn(settings.methods, key)
            return <div key={key}>
              <label><input type="checkbox" disabled={!supported} checked={selected}
                onChange={event => weight(key, event.target.checked ? 1 : undefined)} />{name}</label>
              <input type="number" aria-label={name + 'の重み'} disabled={!selected} step="any" min="0" max="100"
                value={selected ? settings.methods[key] : ''} onChange={event => weight(key, event.target.valueAsNumber || 0)} />
            </div>
          })}</div>
          {available?.methods.includes('vector') && available.vector_model && <p className="search-help">ベクトル方式　{available.vector_model}</p>}
        </fieldset>
        <div className="search-order">
          <label>前処理<select disabled={!available} value={available ? settings.preprocess : ''}
            onChange={event => update({ preprocess: event.target.value })}>
            {available?.preprocess.map(name => <option key={name} value={name}>{preprocessNames[name]}</option>)}
          </select></label>
          <label>並び順<select value={settings.sort} onChange={event => update({ sort: event.target.value as SearchSettings['sort'] })}>
            <option value="relevance">関連度順</option><option value="tree">ツリー順</option>
          </select></label>
        </div>
        {settings.preprocess === 'lindera' && available?.dictionary && <p className="search-help">辞書　{available.dictionary.name}</p>}
        <SearchAnchor key={draft.scope} anchor={anchor} workshops={workshops} tree={tree} across={draft.scope === 'all'}
          book={bookKey} change={anchor => change({ ...draft, anchor })} />
        <details className="search-relations"><summary>関係の重み</summary>
          <p className="search-help">0から10で指定します。0はその関係をたどりません。</p>
          <div>{(Object.keys(relationNames) as (keyof typeof relationNames)[]).map(key =>
            <label key={key}>{relationNames[key]}<input type="number" min="0" max="10" step="1"
              value={draft.weights?.[key] ?? ''} placeholder={String(relationDefaults[key])} onChange={event => {
                const weights = { ...draft.weights }
                if (Number.isFinite(event.target.valueAsNumber)) weights[key] = event.target.valueAsNumber
                else delete weights[key]
                change({ ...draft, weights: Object.keys(weights).length ? weights : undefined })
              }} /></label>)}</div>
        </details>
        <label><input type="checkbox" checked={settings.explain} onChange={event => update({ explain: event.target.checked })} />一致の根拠を表示</label>
        {feedback}
        <div className="search-actions">
          <button type="button" onClick={() => setOpen(false)}>設定を閉じる</button>
          <button type="submit" disabled={disabled}>検索する</button>
        </div>
      </form>
    </WindowWidget>}
  </>
}
