import { useMemo, useState, type KeyboardEvent } from 'react'
import { undo, redo } from 'prosemirror-history'
import { TextSelection, type Command, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import {
  headingCommand, inlineCommand, insertCode, insertTable, linkCommand, listCommand,
  markActive, paragraphCommand, quoteCommand, selectedLink, selectedTable, tableCommand,
} from './commands.ts'
import { linkIssue, schema } from './schema.ts'

export function Toolbar({ state, view }: { state: EditorState; view: EditorView }) {
  const [dialog, setDialog] = useState<{ internal: boolean; target: string; error?: string } | null>(null)
  const { $from } = state.selection
  const parent = $from.parent
  const issues = useMemo(() => {
    const seen = new Set<string>()
    const issues: { href: string; pos: number }[] = []
    state.doc.descendants((node, pos) => {
      for (const mark of node.marks) {
        if (mark.type === schema.marks.link && !seen.has(mark.attrs.key) && linkIssue(mark.attrs.href)) {
          seen.add(mark.attrs.key)
          issues.push({ href: mark.attrs.href, pos })
        }
      }
    })
    return issues
  }, [state.doc])

  function run(command: Command) {
    if (!view.isDestroyed && command(view.state, view.dispatch, view)) view.focus()
  }
  function button(label: string, command: Command, pressed?: boolean) {
    return <button type="button" key={label} disabled={!command(state)} aria-pressed={pressed}
      onMouseDown={event => event.preventDefault()} onClick={() => run(command)}>{label}</button>
  }
  function open(internal: boolean) {
    const link = selectedLink(view.state)
    setDialog({ internal, target: link?.mark.attrs.href ?? (internal ? 'sarcdoc:' : '') })
  }
  function close() {
    setDialog(null)
    view.focus()
  }
  function applyLink() {
    if (!dialog) return
    const href = dialog.target
    const error = linkIssue(href)
    if (error) { setDialog({ ...dialog, error }); return }
    run(linkCommand(href))
    setDialog(null)
  }
  function dialogKeys(event: KeyboardEvent) {
    if (event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return
    if (event.key !== 'Escape' && event.key !== 'Enter') return
    event.preventDefault()
    event.stopPropagation()
    if (event.key === 'Escape') close()
    else applyLink()
  }
  const table = selectedTable(state)
  const inRootHeading = parent.type === schema.nodes.root_heading
  const headingLevel = inRootHeading ? 1 : parent.type === schema.nodes.heading ? parent.attrs.level : ''
  const linkAllowed = parent.type.allowsMarkType(schema.marks.link)
  return <div className="richtext-tools">
    <div className="richtext-toolbar" role="toolbar" aria-label="本文の書式">
      <select aria-label="見出し" value={headingLevel} onChange={event => {
        if (event.target.value) run(headingCommand(Number(event.target.value)))
      }}>
        <option value="">見出し</option>
        {[1, 2, 3, 4, 5, 6].map(level => <option key={level} value={level}>見出し {level}</option>)}
      </select>
      {button('段落', paragraphCommand)}
      {button('太字', inlineCommand('strong'), markActive(state, 'strong'))}
      {button('傍点', inlineCommand('emphasis'), markActive(state, 'emphasis'))}
      {button('行内コード', inlineCommand('code'), markActive(state, 'code'))}
      {button('箇条書き', listCommand(false))}
      {button('番号付きリスト', listCommand(true))}
      {button('引用', quoteCommand)}
      {button('表を挿入', insertTable)}
      {[false, true].map(internal => <button type="button" key={String(internal)} disabled={!linkAllowed}
        onMouseDown={event => event.preventDefault()} onClick={() => open(internal)}>{internal ? '内部リンク' : '外部リンク'}</button>)}
      {button('コードブロック', insertCode)}
      {button('取り消し', undo)}
      {button('やり直し', redo)}
    </div>
    {table && <div className="richtext-toolbar" role="group" aria-label="表の編集">
      {button('行を追加', tableCommand('row-add'))}{button('行を削除', tableCommand('row-remove'))}
      {button('列を追加', tableCommand('col-add'))}{button('列を削除', tableCommand('col-remove'))}
      {button('セルのヘッダー', tableCommand('cell-header'))}{button('行のヘッダー', tableCommand('row-header'))}
      {button('列のヘッダー', tableCommand('col-header'))}{button('表題を編集', tableCommand('caption'))}
      {table.caption && button('表題を削除', tableCommand('caption-remove'))}
    </div>}
    {dialog && <div className="richtext-link" role="group" aria-label="リンクの編集">
      <label>{dialog.internal ? '内部リンク先' : '外部リンク先'}
        <input autoFocus type="text" spellCheck={false} value={dialog.target}
          placeholder={dialog.internal ? 'sarcdoc:文書UUID#アンカー' : 'https://'}
          onKeyDown={dialogKeys} onChange={event => setDialog({ ...dialog, target: event.target.value, error: undefined })} />
      </label>
      <button type="button" onClick={applyLink}>リンクを適用</button>
      {selectedLink(state) && <button type="button" onClick={() => { run(linkCommand(null)); setDialog(null) }}>リンクを解除</button>}
      <button type="button" onClick={close}>閉じる</button>
      {dialog.error && <span role="alert">{dialog.error}</span>}
    </div>}
    {!!issues.length && <div className="richtext-link-issues" role="status">リンク先を確認してください。
      {issues.map(({ href, pos }) => <button type="button" key={pos} onClick={() => {
        view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, pos)).scrollIntoView())
        open(href.startsWith('sarcdoc:'))
      }}>{href || '（空のリンク先）'}</button>)}
    </div>}
  </div>
}
