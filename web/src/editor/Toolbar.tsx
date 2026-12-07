import { useId, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { TextSelection, type Command, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import type { HeaderPosition } from '../reader/types.ts'
import { confirmTableMerge, headingCommand, linkCommand, selectedLink, selectedTable, setTableHeader } from './commands.ts'
import { schema } from './schema.ts'
import { clearTableFeedback, tableFeedback } from './tableFeedback.ts'
import { toolbarCommands, type ToolbarCommand } from './toolbarCommands.ts'
import { basicTab, toolbarOperations, toolbarTabs, type ToolbarGroup, type ToolbarTab } from './toolbarConfig.ts'
import { ToolbarHint, ToolbarHints } from './ToolbarHint.tsx'
import { invalidToolbarLinks, ToolbarLinkOverlay, type LinkOverlayRequest } from './ToolbarLinkOverlay.tsx'
import { getToolbarPresentation } from './toolbarPresentation.ts'

const headings = [1, 2, 3, 4, 5, 6].map(level => ({ level, command: headingCommand(level) }))
type ToolbarControl = HTMLButtonElement | HTMLSelectElement

function revealControl(control: ToolbarControl) {
  const strip = control.closest('.richtext-strip')
  if (!strip) return
  const { left, right } = control.getBoundingClientRect()
  const viewport = strip.getBoundingClientRect()
  if (left < viewport.left) strip.scrollLeft -= viewport.left - left
  else if (right > viewport.right) strip.scrollLeft += right - viewport.right
}

function navigateControls(event: KeyboardEvent, controls: ToolbarControl[]) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey ||
    event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return
  const target = event.target as ToolbarControl
  const index = controls.indexOf(target)
  if (index < 0) return
  let next: ToolbarControl
  switch (event.key) {
    case 'Home': next = controls[0]; break
    case 'End': next = controls[controls.length - 1]; break
    case 'ArrowLeft': next = controls[(index - 1 + controls.length) % controls.length]; break
    case 'ArrowRight': next = controls[(index + 1) % controls.length]; break
    case 'ArrowUp':
    case 'ArrowDown': {
      const group = target.closest('.richtext-toolbar-group-controls')
      if (!group || target.tagName === 'SELECT') return
      const all = Array.from(group.querySelectorAll<ToolbarControl>('button, select'))
      const start = Math.floor(all.indexOf(target) / 3) * 3
      const column = all.slice(start, start + 3).filter(control => !control.disabled)
      const step = event.key === 'ArrowDown' ? 1 : -1
      next = column[(column.indexOf(target) + step + column.length) % column.length]
      break
    }
    default: return
  }
  event.preventDefault()
  event.stopPropagation()
  next.focus({ preventScroll: true })
  revealControl(next)
  return next
}

export function Toolbar({ state, view, title, settings, children }: {
  state?: EditorState; view?: EditorView; title: string; settings: ReactNode; children: ReactNode
}) {
  const id = useId()
  const [selectedId, setSelectedId] = useState(basicTab.id)
  const [operationIndex, setOperationIndex] = useState(-1)
  const [commandIndex, setCommandIndex] = useState(-1)
  const [overlay, setOverlay] = useState<LinkOverlayRequest | null>(null)
  const lastOrdinary = useRef<ToolbarTab>(basicTab)
  const selectedButton = useRef<HTMLButtonElement>(null)
  const cancelMerge = useRef<HTMLButtonElement>(null)
  const commandStrip = useRef<HTMLDivElement>(null)
  const issues = useMemo(() => state ? invalidToolbarLinks(state.doc) : [], [state?.doc])

  const table = state && selectedTable(state)
  const enabled = (tab: ToolbarTab) => !tab.when || !!table
  const activeTab = toolbarTabs.find(tab => tab.id === selectedId && enabled(tab)) ?? lastOrdinary.current
  const activeId = activeTab.id
  useLayoutEffect(() => {
    if (activeId !== selectedId) {
      setSelectedId(activeId)
      setCommandIndex(-1)
    }
  }, [activeId, selectedId])
  useLayoutEffect(() => {
    if (selectedButton.current) revealControl(selectedButton.current)
    if (commandStrip.current) commandStrip.current.scrollLeft = 0
  }, [activeId])

  const documentTab = activeTab.panel === 'document'
  const feedback = state && !documentTab ? tableFeedback(state) : null
  const confirmingMerge = feedback?.kind === 'confirm'
  useLayoutEffect(() => {
    if (confirmingMerge) cancelMerge.current?.focus({ preventScroll: true })
  }, [confirmingMerge])
  const parent = state?.selection.$from.parent
  const headingLevel = parent?.type === schema.nodes.root_heading ? 1 : parent?.type === schema.nodes.heading ? parent.attrs.level : ''
  const allowedHeadings = headings.map(({ command }) => !!state && command(state))
  const linkAllowed = !!state && linkCommand('')(state)
  const link = state && selectedLink(state)

  function selectTab(tab: ToolbarTab) {
    if (!tab.when && !tab.panel) lastOrdinary.current = tab
    if (tab.id !== selectedId) {
      setSelectedId(tab.id)
      setCommandIndex(-1)
    }
  }

  function dispatch(command: Command) {
    return !!view && !view.isDestroyed && command(view.state, view.dispatch, view)
  }

  function focusEditor() {
    if (view && !view.isDestroyed) view.focus()
  }

  function run(command: Command) {
    if (dispatch(command)) focusEditor()
  }

  function cancelMergeOnEscape(event: KeyboardEvent) {
    if (!confirmingMerge || event.key !== 'Escape' || event.defaultPrevented ||
      event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return
    event.preventDefault()
    event.stopPropagation()
    run(clearTableFeedback)
  }

  function open(internal: boolean) {
    if (!view || view.isDestroyed) return
    const previous = selectedLink(view.state)
    setOverlay({ kind: 'link', internal, href: previous?.mark.attrs.href ?? (internal ? 'sarcdoc:' : '') })
  }

  function repair(href: string, pos: number) {
    if (!view || view.isDestroyed) return
    const tr = view.state.tr
    view.dispatch(tr.setSelection(TextSelection.create(tr.doc, pos)).scrollIntoView())
    open(href.startsWith('sarcdoc:'))
  }

  function commandRow(row: ToolbarGroup, label: string, focusedIndex: number, focusAt: (index: number) => void,
    groups?: readonly ToolbarGroup[]) {
    const controls: ToolbarCommand[] = row.commands.map(commandId => toolbarCommands[commandId])
    const available = controls.map(control => {
      if (!state || documentTab) return false
      switch (control.kind) {
        case 'command': return control.command(state)
        case 'heading': return allowedHeadings.some(Boolean)
        case 'header-position': return !!table
        case 'link': return linkAllowed
      }
    })
    const tabStop = available[focusedIndex] ? focusedIndex : available.indexOf(true)

    function renderControl(index: number, groupLabel?: string) {
      const control = controls[index]
      const commandId = row.commands[index]
      const key = `${commandId}-${index}`
      const { hint, text, sample } = getToolbarPresentation(commandId, groupLabel)
      const props = {
        disabled: !available[index],
        tabIndex: index === tabStop ? 0 : -1,
        onFocus: () => focusAt(index),
        'aria-label': control.label,
      }
      if (control.kind === 'heading') {
        return <ToolbarHint key={key} hint={hint}>
          <select {...props} value={headingLevel}
            onChange={event => {
              const heading = headings.find(({ level }) => level === Number(event.target.value))
              if (heading) run(heading.command)
            }}>
            <option value="">{control.label}</option>
            {headings.map(({ level }, i) => <option key={level} value={level}
              disabled={!allowedHeadings[i]}>{control.label} {level}</option>)}
          </select>
        </ToolbarHint>
      }
      if (control.kind === 'header-position') {
        const select = <ToolbarHint key={key} hint={hint}>
          <select {...props} value={table?.headerPosition ?? ''}
            onChange={event => run(setTableHeader(event.currentTarget.value as HeaderPosition))}>
            {!table && <option value="">—</option>}
            <option value="first_row">先頭行</option>
            <option value="first_column">先頭列</option>
            <option value="none">なし</option>
          </select>
        </ToolbarHint>
        return groupLabel === 'ヘッダ' ? select :
          <label key={key} className="richtext-header-position">{control.label}{select}</label>
      }
      const pressed = control.kind === 'command' ? state && control.pressed?.(state)
        : !!link && link.mark.attrs.href.startsWith('sarcdoc:') === control.internal
      return <ToolbarHint key={key} hint={hint}>
        <button {...props} type="button" aria-pressed={pressed}
          className={control.kind === 'command' && control.symbol ? 'richtext-command-symbol' : undefined}
          aria-haspopup={control.kind === 'link' ? 'dialog' : undefined}
          onMouseDown={event => event.preventDefault()}
          onClick={() => control.kind === 'command' ? run(control.command) : open(control.internal)}>
          <span aria-hidden="true" className="richtext-command-glyph" data-sample={sample}>{text}</span>
        </button>
      </ToolbarHint>
    }

    let nextGroupStart = 0
    const content = controls.length > 0 ? <div
      className={groups?.length ? 'richtext-toolbar richtext-toolbar-grouped' : 'richtext-toolbar'}
      role="toolbar" aria-label={label}
      onKeyDown={event => navigateControls(event, Array.from(
        event.currentTarget.querySelectorAll<ToolbarControl>('button:enabled, select:enabled'),
      ))}>
      {groups?.length ? groups.map((group, groupIndex) => {
        const start = nextGroupStart
        nextGroupStart += group.commands.length
        const labelId = `${id}-group-${groupIndex}`
        return <div key={labelId} className="richtext-toolbar-group" role="group" aria-labelledby={labelId}>
          <div className="richtext-toolbar-group-controls">
            {group.commands.map((_, index) => renderControl(start + index, group.label))}
          </div>
          <span id={labelId} className="richtext-toolbar-group-label">{group.label}</span>
        </div>
      }) : controls.map((_, index) => renderControl(index))}
    </div> : null
    return { tabStop, content }
  }

  const operations = commandRow(toolbarOperations, toolbarOperations.label, operationIndex, setOperationIndex)
  const tabCommands = commandRow(activeTab, '本文の書式', commandIndex, setCommandIndex, activeTab.groups)

  const displayTitle = title.trim() || '無題'
  return <><ToolbarHints tabId={activeId} onKeyDown={cancelMergeOnEscape}>
    <div className="editor-operation-header">
      {operations.content && <div className="richtext-strip richtext-operations">{operations.content}</div>}
      <strong className="editor-document-title" title={displayTitle}>{displayTitle}</strong>
    </div>
    <div className="richtext-strip">
      <div className="richtext-tab-row">
        <div className="richtext-tabs" role="tablist" aria-label="文書の編集ツール"
          onKeyDown={event => {
            const tabs = Array.from(event.currentTarget.querySelectorAll<HTMLButtonElement>('button:enabled'))
            const next = navigateControls(event, tabs)
            if (next) {
              const tab = toolbarTabs.find(tab => next.id === `${id}-tab-${tab.id}`)
              if (tab) selectTab(tab)
            }
          }}>
          {toolbarTabs.map(tab => <button type="button" key={tab.id} role="tab" id={`${id}-tab-${tab.id}`}
            ref={tab.id === activeId ? selectedButton : undefined}
            aria-controls={`${id}-panel-${tab.id}`} aria-selected={tab.id === activeId}
            tabIndex={tab.id === activeId ? 0 : -1} disabled={!enabled(tab)}
            onMouseDown={event => {
              if (!tab.panel && view && view.dom.contains(view.dom.ownerDocument.activeElement)) event.preventDefault()
            }}
            onClick={() => selectTab(tab)}>{tab.label}</button>)}
        </div>
        {!documentTab && issues.length > 0 && <button type="button" className="richtext-link-repair" aria-haspopup="dialog"
          onMouseDown={event => event.preventDefault()} onClick={() => setOverlay({ kind: 'issues' })}>リンク先を確認</button>}
      </div>
    </div>
    <div className="richtext-strip richtext-command-strip" hidden={documentTab} ref={commandStrip}>
      {toolbarTabs.filter(tab => !tab.panel).map(tab => <div key={tab.id} role="tabpanel" id={`${id}-panel-${tab.id}`}
        aria-labelledby={`${id}-tab-${tab.id}`} hidden={tab.id !== activeId}
        tabIndex={tab.id === activeId && tabCommands.tabStop === -1 ? 0 : undefined}>
        {tab.id === activeId && (tabCommands.content ??
          <div className="richtext-toolbar-empty">{tab.id === 'functions' ? '登録された関数はありません' : null}</div>)}
      </div>)}
    </div>
    {feedback && <div className="richtext-table-feedback">
      <div id={`${id}-table-feedback`} role="alert">
        <p>{feedback.message}</p>
        {feedback.hint && <p>{feedback.hint}</p>}
      </div>
      {confirmingMerge && <div className="richtext-table-actions">
        <button type="button" aria-describedby={`${id}-table-feedback`}
          onClick={() => run(confirmTableMerge)}>結合する</button>
        <button type="button" aria-describedby={`${id}-table-feedback`} ref={cancelMerge}
          onClick={() => run(clearTableFeedback)}>キャンセル</button>
      </div>}
    </div>}
    {overlay && <ToolbarLinkOverlay key={overlay.kind} request={overlay} issues={issues} canRemove={!!link}
      onClose={() => { setOverlay(null); focusEditor() }} onApply={href => dispatch(linkCommand(href))} onRepair={repair} />}
  </ToolbarHints>
    {toolbarTabs.filter(tab => tab.panel === 'document').map(tab =>
      <section key={tab.id} className="editor-document-settings" role="tabpanel" id={`${id}-panel-${tab.id}`}
        aria-labelledby={`${id}-tab-${tab.id}`} hidden={!documentTab}>{documentTab && settings}</section>)}
    <div className="editor-body-panel" hidden={documentTab} onKeyDownCapture={cancelMergeOnEscape}>{children}</div>
  </>
}
