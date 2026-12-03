import { useId, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react'
import { TextSelection, type Command, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { headingCommand, linkCommand, selectedLink, selectedTable } from './commands.ts'
import { schema } from './schema.ts'
import { toolbarCommands } from './toolbarCommands.ts'
import { basicTab, toolbarTabs, type ToolbarTab } from './toolbarConfig.ts'
import { invalidToolbarLinks, ToolbarLinkOverlay, type LinkOverlayRequest } from './ToolbarLinkOverlay.tsx'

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
  const index = controls.indexOf(event.target as ToolbarControl)
  if (index < 0) return
  let next: ToolbarControl
  switch (event.key) {
    case 'Home': next = controls[0]; break
    case 'End': next = controls[controls.length - 1]; break
    case 'ArrowLeft': next = controls[(index - 1 + controls.length) % controls.length]; break
    case 'ArrowRight': next = controls[(index + 1) % controls.length]; break
    default: return
  }
  event.preventDefault()
  event.stopPropagation()
  next.focus({ preventScroll: true })
  revealControl(next)
  return next
}

export function Toolbar({ state, view }: { state: EditorState; view: EditorView }) {
  const id = useId()
  const [selectedId, setSelectedId] = useState(basicTab.id)
  const [commandIndex, setCommandIndex] = useState(-1)
  const [overlay, setOverlay] = useState<LinkOverlayRequest | null>(null)
  const lastOrdinary = useRef<ToolbarTab>(basicTab)
  const selectedButton = useRef<HTMLButtonElement>(null)
  const commandStrip = useRef<HTMLDivElement>(null)
  const issues = useMemo(() => invalidToolbarLinks(state.doc), [state.doc])

  const inTable = !!selectedTable(state)
  const enabled = (tab: ToolbarTab) => !tab.when || inTable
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

  const { parent } = state.selection.$from
  const headingLevel = parent.type === schema.nodes.root_heading ? 1 : parent.type === schema.nodes.heading ? parent.attrs.level : ''
  const allowedHeadings = headings.map(({ command }) => command(state))
  const linkAllowed = linkCommand('')(state)
  const link = selectedLink(state)
  const controls = activeTab.commands.map(commandId => toolbarCommands[commandId])
  const available = controls.map(control => {
    switch (control.kind) {
      case 'command': return control.command(state)
      case 'heading': return allowedHeadings.some(Boolean)
      case 'link': return linkAllowed
    }
  })
  const firstCommand = available[commandIndex] ? commandIndex : available.indexOf(true)

  function selectTab(tab: ToolbarTab) {
    if (!tab.when) lastOrdinary.current = tab
    if (tab.id !== selectedId) {
      setSelectedId(tab.id)
      setCommandIndex(-1)
    }
  }

  function dispatch(command: Command) {
    return !view.isDestroyed && command(view.state, view.dispatch, view)
  }

  function focusEditor() {
    if (!view.isDestroyed) view.focus()
  }

  function run(command: Command) {
    if (dispatch(command)) focusEditor()
  }

  function open(internal: boolean) {
    if (view.isDestroyed) return
    const previous = selectedLink(view.state)
    setOverlay({ kind: 'link', internal, href: previous?.mark.attrs.href ?? (internal ? 'sarcdoc:' : '') })
  }

  function repair(href: string, pos: number) {
    if (view.isDestroyed) return
    const tr = view.state.tr
    view.dispatch(tr.setSelection(TextSelection.create(tr.doc, pos)).scrollIntoView())
    open(href.startsWith('sarcdoc:'))
  }

  return <div className="richtext-tools">
    <div className="richtext-strip">
      <div className="richtext-tab-row">
        <div className="richtext-tabs" role="tablist" aria-label="本文の編集ツール"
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
              if (view.dom.contains(view.dom.ownerDocument.activeElement)) event.preventDefault()
            }}
            onClick={() => selectTab(tab)}>{tab.label}</button>)}
        </div>
        {issues.length > 0 && <button type="button" className="richtext-link-repair" aria-haspopup="dialog"
          onMouseDown={event => event.preventDefault()} onClick={() => setOverlay({ kind: 'issues' })}>リンク先を確認</button>}
      </div>
    </div>
    <div className="richtext-strip" ref={commandStrip}>
      {toolbarTabs.map(tab => <div key={tab.id} role="tabpanel" id={`${id}-panel-${tab.id}`}
        aria-labelledby={`${id}-tab-${tab.id}`} hidden={tab.id !== activeId}
        tabIndex={tab.id === activeId && firstCommand === -1 ? 0 : undefined}>
        {tab.id === activeId && (controls.length
          ? <div className="richtext-toolbar" role="toolbar" aria-label="本文の書式"
            onKeyDown={event => navigateControls(event, Array.from(
              event.currentTarget.querySelectorAll<ToolbarControl>('button:enabled, select:enabled'),
            ))}>
            {controls.map((control, index) => {
              const key = `${activeTab.commands[index]}-${index}`
              const props = {
                disabled: !available[index],
                tabIndex: index === firstCommand ? 0 : -1,
                onFocus: () => setCommandIndex(index),
              }
              if (control.kind === 'heading') {
                return <select key={key} {...props} aria-label={control.label} value={headingLevel}
                  onChange={event => {
                    const heading = headings.find(({ level }) => level === Number(event.target.value))
                    if (heading) run(heading.command)
                  }}>
                  <option value="">{control.label}</option>
                  {headings.map(({ level }, index) => <option key={level} value={level}
                    disabled={!allowedHeadings[index]}>{control.label} {level}</option>)}
                </select>
              }
              const pressed = control.kind === 'command' ? control.pressed?.(state)
                : !!link && link.mark.attrs.href.startsWith('sarcdoc:') === control.internal
              return <button key={key} {...props} type="button" aria-pressed={pressed}
                aria-haspopup={control.kind === 'link' ? 'dialog' : undefined}
                onMouseDown={event => event.preventDefault()}
                onClick={() => control.kind === 'command' ? run(control.command) : open(control.internal)}>{control.label}</button>
            })}
          </div>
          : <div className="richtext-toolbar-empty">{tab.id === 'functions' ? '登録された関数はありません' : null}</div>)}
      </div>)}
    </div>
    {overlay && <ToolbarLinkOverlay key={overlay.kind} request={overlay} issues={issues} canRemove={!!link}
      onClose={() => { setOverlay(null); focusEditor() }} onApply={href => dispatch(linkCommand(href))} onRepair={repair} />}
  </div>
}
