import { useId, useState } from 'react'
import { DocumentContent } from './DocumentContent'
import { actions, candidateKey, kinds, unresolved } from './transfer.ts'
import type { Conflict, Content, Decision, Preview, PreviewItem } from './transferApi.ts'
import type { Entry } from './types.ts'

function description(entry: Entry) {
  const scope = entry.scope === 'book' ? 'Book ' : entry.scope === 'workshop' ? 'Workshop ' : entry.scope === 'global' ? 'Global ' : ''
  return scope + kinds[entry.kind] + ' ・ ' + entry.title + (entry.id ? '（' + entry.id + '）' : '')
}

function Version({ label, content }: { label: string; content: Content | null }) {
  const id = useId()
  return <section className="transfer-version" aria-label={label}>
    <h3>{label}</h3>
    <div className="transfer-content" tabIndex={0}>
      {content ? <>
        <strong>{content.title}</strong>
        {content.short_summary && <p>一言要約　{content.short_summary}</p>}
        {content.overview_markdown && <p>概要　{content.overview_markdown}</p>}
        {content.body ? <DocumentContent body={content.body} tabId={id} archivePreview /> : <p>本文なし</p>}
        {content.body?.metadata?.exports?.map(item => <p key={item.id}>輸出　{item.name}</p>)}
        {content.body?.metadata?.links?.map(({ label, href }, index) =>
          <p key={index}>{label}（{href}）</p>)}
      </> : <p>表示する内容がありません。</p>}
    </div>
  </section>
}

type Update = (value: Decision) => void

function BlockChoice({ block, decision, update }: { block: Conflict; decision: Decision; update: Update }) {
  const name = useId()
  const choice = decision.choices?.[block.key]
  return <fieldset className="transfer-block">
    <legend>{block.label} ・ {choice ? '選択済み' : '未選択'}</legend>
    {block.diff.length > 0 && <div className="transfer-diff">
      {block.diff.map(({ kind, text }, index) => kind === 'insert' ? <ins key={index}>{text}</ins>
        : kind === 'delete' ? <del key={index}>{text}</del> : text)}
    </div>}
    <div className="transfer-options">
      {(['current', 'incoming'] as const).map(side => <label key={side}>
        <input type="radio" name={name} checked={choice === side}
          onChange={() => update({ ...decision, choices: { ...decision.choices, [block.key]: side } })} />
        {side === 'current' ? '現在の内容' : 'アップロードの内容'}
      </label>)}
    </div>
  </fieldset>
}

function Resolution({ item, entries, decision, update }: {
  item: PreviewItem; entries: Map<string, Entry>; decision?: Decision; update: Update
}) {
  const name = useId()
  const target = candidateKey(item, decision)
  const action = decision?.action ?? item.action
  const source = item.source
  const parent = item.entry.parent && entries.get(item.entry.parent)
  const addedTags = item.added_tags?.map(key => entries.get(key)?.title ?? key)
  const merge = action === 'merge' || (action === 'conflict' && item.can_merge && item.conflicts.length > 0)
  const currentVersion = item.current?.body?.schema_version
  const incomingVersion = item.incoming?.body?.schema_version
  const legacyReplacement = !!currentVersion && !!incomingVersion && currentVersion > incomingVersion
  return <>
    {item.candidates.length > 1 && <label>既存の候補
      <select value={target ?? ''} onChange={event => update({ source, target: event.target.value, action: 'keep' })}>
        <option value="" disabled>比較する文書を選択してください</option>
        {item.candidates.map(entry => <option key={entry.key} value={entry.key}>
          {description(entry)} ・ {entry.key}
        </option>)}
      </select>
    </label>}
    {item.candidates.length === 1 && <p>既存の候補　{description(item.candidates[0])}</p>}
    {target && <fieldset className="transfer-resolution">
      <legend>反映方法</legend>
      <div className="transfer-options">
        {(['merge', 'keep', 'replace', 'copy'] as const).map(value => <label key={value}>
          <input type="radio" name={name} checked={action === value}
            disabled={(value === 'merge' && !item.can_merge) || (value === 'replace' && legacyReplacement)}
            onChange={() => update({ source, target, action: value })} />
          {actions[value]}
        </label>)}
      </div>
      {!item.can_merge && <small>共通の比較基準がないため、マージは選べません。</small>}
      {legacyReplacement && <small>v{incomingVersion} の本文で v{currentVersion} の本文を上書きできません。元の内容は「別名で追加」で取り込めます。</small>}
      {action === 'copy' && <label>新しいタイトル
        <input type="text" placeholder={item.entry.title} value={decision?.title ?? ''}
          onChange={event => update({ source, target, action: 'copy', title: event.target.value || undefined })} />
      </label>}
    </fieldset>}
    {target && merge && item.conflicts.length > 0 && <>
      <p>競合する箇所ごとに、残す内容を選んでください。未選択の箇所は現在の内容で仮表示します。</p>
      {item.conflicts.map(block => <BlockChoice key={block.key} block={block} update={update}
        decision={{ source, target, action: 'merge', choices: decision?.choices }} />)}
    </>}
    <p className="transfer-placement">反映先　{parent && parent.title + ' / '}{description(item.entry)}</p>
    {!!addedTags?.length && <p>追加するタグ　{addedTags.join('、')}</p>}
    {item.entry.scope === 'global' ? <p>追加先の Global タグをそのまま使います。</p>
      : item.action === 'add' ? <Version label="追加する内容" content={item.result} />
      : <div className="transfer-comparison">
      <Version label="現在" content={item.current} />
      <Version label="アップロード" content={item.incoming} />
      <Version label="結果" content={item.result} />
    </div>}
  </>
}

export function TransferPreview({ preview, decisions, update, locked }: {
  preview: Preview; decisions: ReadonlyMap<string, Decision>; update: Update; locked: boolean
}) {
  const [selected, setSelected] = useState<string>()
  const pending = preview.items.filter(item => unresolved(item, decisions.get(item.source)))
  const item = preview.items.find(row => row.source === selected) ?? pending[0]
    ?? preview.items.find(row => row.candidates.length) ?? preview.items[0]
  if (!item) return <p>反映する文書はありません。</p>
  const next = pending.find(row => row.source !== item.source)
  return <>
    <div className="transfer-index">
      <label>反映する文書（{preview.items.length}件）・ 画像 {preview.images}件
        <select value={item.source} onChange={event => setSelected(event.target.value)}>
          {preview.items.map(row => <option key={row.source} value={row.source}>
            【{unresolved(row, decisions.get(row.source)) ? actions.conflict : actions[row.action]}】{description(row.entry)}
          </option>)}
        </select>
      </label>
      {next && <button type="button" onClick={() => setSelected(next.source)}>未解決へ（{pending.length}件）</button>}
    </div>
    <fieldset className="transfer-review" disabled={locked} key={item.source}>
      <Resolution item={item} entries={new Map(preview.items.map(row => [row.entry.key, row.entry]))}
        decision={decisions.get(item.source)}
        update={decision => { setSelected(item.source); update(decision) }} />
    </fieldset>
  </>
}
