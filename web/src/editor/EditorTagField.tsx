import { useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import { owningBook } from '../reader/documentMenu.ts'
import type { Entry, Tree } from '../reader/types.ts'
import type { OpenLinkedEntry } from '../reader/useDocumentLinkNavigation.ts'
import { EditorTagCreation } from './EditorTagCreation.tsx'
import './editor-tags.css'

export interface EditorTagFieldProps {
  tags: Entry[]
  tree?: Tree
  entry: Entry
  disabled: boolean
  onChange: (tag: Entry, assigned: boolean) => void
  onCreated: (tag: Entry) => void
  onOpenLink?: OpenLinkedEntry
}

const scopeLabels = { global: 'Global', workshop: 'WorkShop Local', book: 'Book Local' } as const

/** Match Catalog.can_assign using the editor's source tree, including nested pages. */
function editorTagOptions(tree: Tree | undefined, entry: Entry): { book?: Entry; tags: Entry[] } {
  const source = tree?.entries.find(row => row.key === entry.key)
  if (!tree || !source || source.kind === 'tag') return { tags: [] }
  const book = owningBook(source, tree) ?? undefined
  const tags = tree.entries.filter(tag => tag.kind === 'tag' && (
    tag.scope === 'global' || (tag.workshop === source.workshop && (
      tag.scope === 'workshop' || (tag.scope === 'book' && tag.parent === book?.key)
    ))
  ))
  return { book, tags }
}

function TagLabel({ tag }: { tag: Entry }) {
  return <><span className="editor-tag-chip__label">{tag.title}</span>
    {tag.scope && <span className="editor-tag-chip__scope">{scopeLabels[tag.scope]}</span>}</>
}

export function EditorTagField({ tags, tree, entry, disabled, onChange, onCreated, onOpenLink }: EditorTagFieldProps) {
  const listId = useId()
  const group = useRef<HTMLDivElement>(null)
  const list = useRef<HTMLUListElement>(null)
  const measure = useRef<HTMLDivElement>(null)
  const createButton = useRef<HTMLButtonElement>(null)
  const pickerButton = useRef<HTMLButtonElement>(null)
  const [expanded, setExpanded] = useState(false)
  const [overflow, setOverflow] = useState(false)
  const [dialog, setDialog] = useState<'create' | 'pick' | null>(null)
  const options = useMemo(() => editorTagOptions(tree, entry), [tree, entry])
  const definitions = useMemo(() => new Map(options.tags.map(tag => [tag.key, tag])), [options])
  const assigned = tags.map(tag => definitions.get(tag.key) ?? tag)
  const assignedKeys = new Set(assigned.map(tag => tag.key))
  const sourceReady = !!tree && !!options.book

  useLayoutEffect(() => {
    const area = group.current!
    const row = list.current!
    const ruler = measure.current!
    const viewport = row.parentElement!
    function update() {
      // Measure the unwrapped chips against the row before allocating space for ▼.
      const inset = viewport.getBoundingClientRect().width - row.getBoundingClientRect().width
      const overflows = ruler.getBoundingClientRect().width > area.clientWidth - inset + 0.5
      setOverflow(overflows)
      if (!overflows) setExpanded(false)
    }
    update()
    const observer = new ResizeObserver(update)
    observer.observe(area)
    observer.observe(ruler)
    return () => observer.disconnect()
  }, [])

  return <section className="editor-tag-field" aria-label="タグ">
    <div className="editor-tag-field__row">
      <div className="editor-tag-field__group" ref={group}>
        <div className="editor-tag-field__viewport">
          <ul id={listId} ref={list} className={`editor-tag-list${expanded ? ' editor-tag-list--expanded' : ''}`} aria-label="割り当てるタグ">
            {assigned.map(tag => <li key={tag.key}
              className="editor-tag-chip" data-scope={tag.scope} title={tag.title}>
              <TagLabel tag={tag} />
              <button type="button" className="editor-tag-chip__remove" disabled={disabled}
                aria-label={`${tag.title}の割り当てを解除`} onClick={event => {
                  // A removed chip must not strand keyboard focus on the body.
                  if (event.currentTarget === document.activeElement) pickerButton.current?.focus()
                  onChange(tag, false)
                }}>×</button>
            </li>)}
            {!assigned.length && <li className="editor-tag-field__placeholder">タグなし</li>}
          </ul>
          <div ref={measure} className="editor-tag-measure" aria-hidden="true" inert>
            {assigned.map(tag => <span key={tag.key} className="editor-tag-chip" data-scope={tag.scope}>
              <TagLabel tag={tag} /><span className="editor-tag-chip__remove">×</span>
            </span>)}
          </div>
        </div>
        {overflow && <button type="button" className="editor-tag-field__action"
          aria-label={expanded ? 'タグを折りたたむ' : 'すべてのタグを表示'} aria-expanded={expanded}
          aria-controls={listId} onClick={() => setExpanded(value => !value)}>{expanded ? '▲' : '▼'}</button>}
      </div>
      <button ref={createButton} type="button" className="editor-tag-field__action" aria-label="新規タグを作成"
        disabled={disabled || !sourceReady} onClick={() => setDialog('create')}>＋</button>
      <button ref={pickerButton} type="button" className="editor-tag-field__action" aria-label="タグを選択"
        disabled={disabled || !sourceReady} onClick={() => setDialog('pick')}>🔍</button>
    </div>
    {dialog === 'create' && sourceReady && <EditorTagCreation tree={tree!} book={options.book} disabled={disabled}
      close={() => setDialog(null)} onCreated={onCreated} onOpenLink={onOpenLink} returnFocusRef={createButton} />}
    {dialog === 'pick' && <WindowWidget title="タグを選択" mode="modal" className="editor-tag-picker"
      onClose={() => setDialog(null)} returnFocusRef={pickerButton}>
      <div onKeyDown={event => {
        if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
          event.preventDefault(); event.stopPropagation()
        }
      }}>
        <p>割り当て・解除は文書の「保存」で反映されます。</p>
        {!sourceReady ? <p role="status">元のWorkShopのタグ一覧を読み込み中です。</p> : <>
          <ul className="editor-tag-picker__list" aria-label="使用できるタグ">
            {options.tags.map(tag => <li key={tag.key}>
              <label className="editor-tag-picker__option">
                <input type="checkbox" checked={assignedKeys.has(tag.key)} disabled={disabled}
                  onChange={event => onChange(tag, event.target.checked)} />
                <span className="editor-tag-chip" data-scope={tag.scope}><TagLabel tag={tag} /></span>
                <span className="editor-tag-picker__identity">{tag.id || tag.key}</span>
                {assignedKeys.has(tag.key) && <span className="editor-tag-picker__assigned">割り当て済み</span>}
              </label>
            </li>)}
          </ul>
          {!options.tags.length && <p role="status">使用できるタグはありません。</p>}
        </>}
        <button type="button" onClick={() => setDialog(null)}>完了</button>
      </div>
    </WindowWidget>}
  </section>
}
