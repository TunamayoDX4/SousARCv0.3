import { selectedReference, type ReferenceAction } from './referenceActions.ts'
import { referenceLabels } from './referenceTargets.ts'
import { useId, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { TextSelection, type Command, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import type { HeaderPosition } from '../reader/types.ts'
import { confirmTableMerge, headingCommand, linkCommand, linkSelectionState, selectedTable, setTableHeader } from './commands.ts'
import { sameClipboardTarget } from './editorClipboard.ts'
import { applyPickedLink } from './editorLinkPaste.ts'
import { canInsertImage, type OpenImage } from './imageActions.ts'
import type { LinkPickerContext } from './linkPicker.ts'
import { formatStatus, type OpenFormat } from './formatActions.ts'
import { canInsertFunction, editBodyFunction, type BodyRequest } from './bodyFunctions.ts'
import { functionTarget, type FunctionRequest } from './functionCells.ts'
import { schema } from './schema.ts'
import { clearTableFeedback, tableFeedback } from './tableFeedback.ts'
import { isTableCellSelection } from './tableNavigation.ts'
import { toolbarCommands, type ToolbarCommand, type ToolbarCommandId } from './toolbarCommands.ts'
import { basicTab, toolbarOperations, toolbarTabs, type ToolbarGroup, type ToolbarTab } from './toolbarConfig.ts'
import { ToolbarHint, ToolbarHints, ToolbarKeytip, ToolbarKeytipPicker } from './ToolbarHint.tsx'
import { createToolbarKeytipKeys } from './toolbarKeytipKeys.ts'
import { invalidToolbarLinks, ToolbarLinkOverlay, type LinkOverlayRequest } from './ToolbarLinkOverlay.tsx'
import { getToolbarPresentation } from './toolbarPresentation.ts'

const headings = [1, 2, 3, 4, 5, 6].map(level => ({ level, command: headingCommand(level) }))
const headerPositions = [
  { value: 'first_row', label: '先頭行' },
  { value: 'first_column', label: '先頭列' },
  { value: 'none', label: 'なし' },
] as const
type ToolbarControl = HTMLButtonElement | HTMLSelectElement
type PickerOption = { label: string; disabled: boolean; command: Command }
type KeytipMode =
  | { kind: 'tabs' }
  | { kind: 'groups'; tab: ToolbarTab }
  | { kind: 'commands'; tab: ToolbarTab; group: ToolbarGroup }
  | { kind: 'picker'; anchor: HTMLSelectElement; label: string; options: PickerOption[]; index: number }
type KeytipOrigin = { element: HTMLElement; tab: ToolbarTab }

function revealControl(control: Element) {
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

export function Toolbar({ state, view, title, settings, children, revealBody, active, linkContext, overlay, setOverlay, openFormat, openImage, openFormula, onReference, canOpenSource, canInspect }: {
  state?: EditorState; view?: EditorView; title: string; settings: ReactNode; children: ReactNode; revealBody?: boolean
  active: boolean; linkContext?: LinkPickerContext; openFormat: OpenFormat; openImage: OpenImage
  overlay: LinkOverlayRequest | null
  setOverlay: (request: LinkOverlayRequest | null) => void
  onReference?: (action: ReferenceAction) => void
  canOpenSource?: boolean
  canInspect?: boolean
  openFormula?: (request: FunctionRequest | BodyRequest) => void
}) {
  const id = useId()
  const [selectedId, setSelectedId] = useState(basicTab.id)
  const [operationIndex, setOperationIndex] = useState(-1)
  const [commandIndex, setCommandIndex] = useState(-1)
  const overlayWasOpen = useRef(false)
  const [keytipMode, setKeytipMode] = useState<KeytipMode | null>(null)
  const currentMode = useRef<KeytipMode | null>(null)
  const keytipOrigin = useRef<KeytipOrigin | null>(null)
  const pendingFocus = useRef<KeytipOrigin | 'tab' | null>(null)
  const [keys] = useState(createToolbarKeytipKeys)
  const tools = useRef<HTMLDivElement>(null)
  const lastOrdinary = useRef<ToolbarTab>(basicTab)
  const selectedButton = useRef<HTMLButtonElement>(null)
  const cancelMerge = useRef<HTMLButtonElement>(null)
  const commandStrip = useRef<HTMLDivElement>(null)
  const issues = useMemo(() => state ? invalidToolbarLinks(state.doc) : [], [state?.doc])

  const reference = state && selectedReference(state)
  const table = state && selectedTable(state)
  const enabled = (tab: ToolbarTab) => !tab.when || !!table
  const selectedTab = toolbarTabs.find(tab => tab.id === selectedId && enabled(tab)) ?? lastOrdinary.current
  const activeTab = revealBody && selectedTab.panel === 'document' ? lastOrdinary.current : selectedTab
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
  const link = state && linkSelectionState(state)
  const overlayCurrent = active && view && overlay && sameClipboardTarget(view, overlay.state)
  useLayoutEffect(() => {
    if (overlay && !overlayCurrent) setOverlay(null)
    // Returning DOM focus from the modal alone does not restore ProseMirror's selection.
    if (!overlay && overlayWasOpen.current && active && view && !view.isDestroyed) view.focus()
    overlayWasOpen.current = !!overlayCurrent
  }, [overlay, overlayCurrent, active, view])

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
    const previous = linkSelectionState(view.state)
    setOverlay({ kind: 'link', internal, state: view.state, href: previous.href ?? '' })
  }

  function repair(href: string, pos: number) {
    if (!view || view.isDestroyed) return
    const tr = view.state.tr
    view.dispatch(tr.setSelection(TextSelection.create(tr.doc, pos)).scrollIntoView())
    open(href.startsWith('sarcdoc:'))
  }

  function changeKeytipMode(mode: KeytipMode | null) {
    currentMode.current = mode
    setKeytipMode(mode)
  }

  function focusOrigin(element: HTMLElement) {
    if (element === view?.dom) focusEditor()
    else {
      element.focus({ preventScroll: true })
      if (element instanceof HTMLButtonElement || element instanceof HTMLSelectElement) revealControl(element)
    }
  }

  function finishKeytips(restore = false) {
    const origin = keytipOrigin.current
    keytipOrigin.current = null
    changeKeytipMode(null)
    if (!restore || !origin) return
    if (origin.element.isConnected && !origin.element.closest('[hidden]')) focusOrigin(origin.element)
    else {
      pendingFocus.current = origin
      if (enabled(origin.tab)) selectTab(origin.tab)
    }
  }

  function commandControlId(tab: ToolbarTab, index: number) {
    return `${id}-command-${tab.id}-${index}`
  }

  function activateKeytipCommand(tab: ToolbarTab, group: ToolbarGroup, commandId: ToolbarCommandId) {
    let index = group.commands.indexOf(commandId)
    for (const sibling of tab.groups ?? []) {
      if (sibling === group) break
      index += sibling.commands.length
    }
    const control = tools.current?.ownerDocument.getElementById(commandControlId(tab, index))
    if (control instanceof HTMLButtonElement && !control.disabled) {
      finishKeytips()
      control.click()
      return
    }
    if (!(control instanceof HTMLSelectElement) || control.disabled) return
    const heading = commandId === 'heading'
    const options = heading ? headings.map(({ level, command }, i) => ({
      label: `${toolbarCommands.heading.label} ${level}`, disabled: !allowedHeadings[i], command,
    })) : headerPositions.map(({ value, label }) => ({ label, disabled: false, command: setTableHeader(value) }))
    const selected = heading ? Number(headingLevel) - 1
      : headerPositions.findIndex(({ value }) => value === table?.headerPosition)
    revealControl(control)
    changeKeytipMode({
      kind: 'picker', anchor: control, options, label: toolbarCommands[commandId].label,
      index: options[selected] && !options[selected].disabled ? selected : options.findIndex(option => !option.disabled),
    })
  }

  function choosePickerOption(picker: Extract<KeytipMode, { kind: 'picker' }>, index: number) {
    const option = picker.options[index]
    if (!option || option.disabled) return
    finishKeytips(true)
    run(option.command)
  }

  useLayoutEffect(() => {
    const ribbon = tools.current
    if (!ribbon) return
    const scope = ribbon.closest<HTMLElement>('.richtext-editor') ?? ribbon
    const editorRoot = ribbon.closest('.richtext-editor')
    function isInEditor(target: EventTarget | null): target is HTMLElement {
      return target instanceof HTMLElement && scope.contains(target) && target.closest('.richtext-editor') === editorRoot
    }
    function ownsKeyboard(target: EventTarget | null): target is HTMLElement {
      return isInEditor(target) && !overlay && !confirmingMerge &&
        !target.closest('.sousarc-code, .cm-editor, [role="menu"]') &&
        target.closest('dialog[open]') === scope.closest('dialog[open]')
    }
    function rememberFocus(target: HTMLElement) {
      if (!keytipOrigin.current) keytipOrigin.current = { element: target, tab: activeTab }
    }
    function openTab(tab: ToolbarTab, target: HTMLElement) {
      if (!enabled(tab)) return
      rememberFocus(target)
      if (tab.id !== activeId && (target.closest('.richtext-command-strip, .editor-document-settings') ||
        (tab.panel && target.closest('.editor-body-panel')))) pendingFocus.current = 'tab'
      selectTab(tab)
      if (tab.groups?.some(group => group.keys?.length)) changeKeytipMode({ kind: 'groups', tab })
      else if (tab.commandKeys && Object.keys(tab.commandKeys).length) changeKeytipMode({ kind: 'commands', tab, group: tab })
      else finishKeytips()
    }
    function keyDown(event: globalThis.KeyboardEvent) {
      const target = event.target
      if (!ownsKeyboard(target)) {
        if (isInEditor(target) && keys.consumesRepeat(event)) {
          event.preventDefault()
          event.stopPropagation()
        }
        return
      }
      const mode = currentMode.current
      const inCell = view?.editable && view.dom.contains(target) && isTableCellSelection(view.state.selection)
      const action = keys.down(event, mode?.kind === 'picker' ? 'picker' : mode ? 'keytips' : 'idle',
        key => toolbarTabs.some(tab => tab.keys?.includes(key)), inCell)
      if (!action) return
      if (action.type === 'dismiss') {
        finishKeytips(mode?.kind === 'picker')
        return
      }
      event.preventDefault()
      event.stopPropagation()
      if (action.type === 'escape') finishKeytips(true)
      if (action.type === 'tab' || (action.type === 'key' && mode?.kind === 'tabs')) {
        const tab = toolbarTabs.find(tab => tab.keys?.includes(action.key))
        if (tab) openTab(tab, target)
        return
      }
      if (action.type !== 'key' || !mode) return
      if (mode.kind === 'groups') {
        const groups = mode.tab.groups ?? []
        const group = groups.find(group => group.keys?.includes(action.key))
        if (group) {
          const groupIndex = groups.indexOf(group)
          const element = scope.ownerDocument.getElementById(`${id}-group-${groupIndex}`)?.parentElement
          if (element) revealControl(element)
          changeKeytipMode({ kind: 'commands', tab: mode.tab, group })
        }
      } else if (mode.kind === 'commands') {
        const command = mode.group.commands.find(command => mode.group.commandKeys?.[command]?.includes(action.key))
        if (command) activateKeytipCommand(mode.tab, mode.group, command)
      } else if (mode.kind === 'picker') {
        if (action.key === 'enter' || action.key === ' ') {
          choosePickerOption(mode, mode.index)
          return
        }
        const options = mode.options.flatMap((option, i) => option.disabled ? [] : [i])
        const current = options.indexOf(mode.index)
        let next: number
        switch (action.key) {
          case 'arrowup': next = Math.max(0, current - 1); break
          case 'arrowdown': next = Math.min(options.length - 1, current + 1); break
          case 'home': next = 0; break
          case 'end': next = options.length - 1; break
          default: return
        }
        changeKeytipMode({ ...mode, index: options[next] })
      }
    }
    function keyUp(event: globalThis.KeyboardEvent) {
      const target = event.target
      if (!ownsKeyboard(target)) {
        keys.reset()
        return
      }
      const action = keys.up(event)
      if (!action) return
      if (action.type === 'toggle' && !currentMode.current &&
        !toolbarTabs.some(tab => enabled(tab) && tab.keys?.length)) return
      event.preventDefault()
      event.stopPropagation()
      if (action.type !== 'toggle') return
      if (currentMode.current) finishKeytips(true)
      else {
        rememberFocus(target)
        changeKeytipMode({ kind: 'tabs' })
      }
    }
    function abandon() {
      keys.reset()
      if (currentMode.current) finishKeytips()
    }
    function pointerDown(event: PointerEvent) {
      if (event.target instanceof Element && event.target.closest('.richtext-keytip-picker')) return
      abandon()
    }
    function focusOut(event: FocusEvent) {
      if (!pendingFocus.current && !isInEditor(event.relatedTarget)) abandon()
    }
    scope.addEventListener('keydown', keyDown, true)
    scope.addEventListener('keyup', keyUp, true)
    scope.addEventListener('pointerdown', pointerDown, true)
    scope.addEventListener('focusout', focusOut, true)
    scope.addEventListener('contextmenu', abandon, true)
    scope.addEventListener('compositionstart', abandon, true)
    return () => {
      scope.removeEventListener('keydown', keyDown, true)
      scope.removeEventListener('keyup', keyUp, true)
      scope.removeEventListener('pointerdown', pointerDown, true)
      scope.removeEventListener('focusout', focusOut, true)
      scope.removeEventListener('contextmenu', abandon, true)
      scope.removeEventListener('compositionstart', abandon, true)
    }
  })
  useLayoutEffect(() => {
    const target = pendingFocus.current
    if (!target) return
    let element: HTMLElement | null = selectedButton.current
    if (target !== 'tab') {
      element = target.element.isConnected ? target.element :
        tools.current?.ownerDocument.getElementById(target.element.id) ?? element
      if (element?.closest('[hidden]')) element = selectedButton.current
    }
    if (element) focusOrigin(element)
    pendingFocus.current = null
  })
  useLayoutEffect(() => {
    if (keytipMode && (overlay || confirmingMerge || ('tab' in keytipMode && keytipMode.tab.id !== activeId) ||
      (keytipMode.kind === 'picker' && !keytipMode.anchor.isConnected))) finishKeytips()
  }, [activeId, confirmingMerge, keytipMode, overlay])

  function commandRow(row: ToolbarGroup, label: string, focusedIndex: number, focusAt: (index: number) => void,
    tab?: ToolbarTab) {
    const groups = tab?.groups
    const controls: ToolbarCommand[] = row.commands.map(commandId => toolbarCommands[commandId])
    const formats = controls.map(control => control.kind === 'format' && state && !documentTab
      ? formatStatus(state, control.format) : undefined)
    const available = controls.map((control, index) => {
      if (control.kind === 'reference' && control.action === 'usages') return !!canInspect && !!onReference && !documentTab
      if (!state || documentTab) return false
      switch (control.kind) {
        case 'command': return control.command(state)
        case 'heading': return allowedHeadings.some(Boolean)
        case 'header-position': return !!table
        case 'link': return !!link?.canApply
        case 'format': return !!formats[index]?.enabled
        case 'image': return canInsertImage(state)
        case 'reference':
          if (!onReference) return false
          if (control.action === 'open') return !!reference && canOpenSource
          if (control.action === 'refresh') return !!reference || !!functionTarget(state)?.input ||
            !!editBodyFunction(state)?.original?.outputs.some(output => output.formula.input)
          if (control.action === 'edit' || control.action === 'remove') return !!reference
          return true
        case 'body-formula': return !!openFormula && canInsertFunction(state, control.type)
        case 'formula': {
          if (control.edit && editBodyFunction(state)) return !!openFormula
          const target = functionTarget(state)
          return !!openFormula && !!target && (target.source !== undefined) === control.edit
        }
      }
    })
    const tabStop = available[focusedIndex] ? focusedIndex : available.indexOf(true)

    function renderControl(index: number, group: ToolbarGroup = row) {
      const control = controls[index]
      const commandId = row.commands[index]
      const key = `${commandId}-${index}`
      const groupLabel = group === row ? undefined : group.label
      const { hint, text, sample } = getToolbarPresentation(commandId, groupLabel)
      const keytips = tab && keytipMode?.kind === 'commands' && keytipMode.group === group && available[index]
        ? group.commandKeys?.[commandId] : undefined
      const controlId = tab ? commandControlId(tab, index) : undefined
      const props = {
        id: controlId,
        disabled: !available[index],
        tabIndex: index === tabStop ? 0 : -1,
        onFocus: () => focusAt(index),
        'aria-label': control.label,
      }
      const pickerOpen = keytipMode?.kind === 'picker' && keytipMode.anchor.id === controlId
      const pickerProps = pickerOpen ? { 'aria-controls': `${id}-keytip-picker`, 'aria-expanded': true } : {}
      if (control.kind === 'heading') {
        return <ToolbarHint key={key} hint={hint} keys={keytips}>
          <select {...props} {...pickerProps} value={headingLevel}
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
        const select = <ToolbarHint key={key} hint={hint} keys={keytips}>
          <select {...props} {...pickerProps} value={table?.headerPosition ?? ''}
            onChange={event => run(setTableHeader(event.currentTarget.value as HeaderPosition))}>
            {!table && <option value="">—</option>}
            {headerPositions.map(({ value, label }) => <option key={value} value={value}>{label}</option>)}
          </select>
        </ToolbarHint>
        return groupLabel === 'ヘッダ' ? select :
          <label key={key} className="richtext-header-position">{control.label}{select}</label>
      }
      const { pressed: formatPressed, swatch } = formats[index] ?? {}
      const pressed = control.kind === 'format' ? formatPressed : control.kind === 'command' ? state && control.pressed?.(state)
        : control.kind === 'link' ? link?.href != null && link.href.startsWith('sarcdoc:') === control.internal : undefined
      return <ToolbarHint key={key} hint={hint} keys={keytips}>
        <button {...props} type="button" aria-pressed={pressed}
          className={control.kind === 'command' && control.symbol ? 'richtext-command-symbol' : undefined}
          aria-haspopup={control.kind === 'command' ||
            (control.kind === 'reference' && ['open', 'refresh'].includes(control.action)) ? undefined : 'dialog'}
          onMouseDown={event => event.preventDefault()}
          onClick={() => {
            if (control.kind === 'command') run(control.command)
            else if (control.kind === 'link') open(control.internal)
            else if (control.kind === 'image') {
              if (view) openImage({ state: view.state, action: 'insert' })
            }
            else if (control.kind === 'reference') onReference?.(control.action)
            else if (control.kind === 'body-formula') {
              if (view && !view.composing && canInsertFunction(view.state, control.type)) {
                openFormula?.({ state: view.state, type: control.type })
              }
            }
            else if (control.kind === 'formula') {
              const target = view && (editBodyFunction(view.state) ?? functionTarget(view.state))
              if (target && !view?.composing) openFormula?.(target)
            }
            else if (state) openFormat({ state, format: control.format })
          }}>
          {(commandId === 'text_color' || commandId === 'background_color') &&
            <span aria-hidden="true" className="editor-color-indicator" data-mixed={swatch === 'mixed' || undefined}
              style={{ backgroundColor: swatch === 'mixed' ? undefined : swatch ?? (commandId === 'text_color' ? 'var(--ink)' : 'var(--surface)') }} />}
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
            {group.commands.map((_, index) => renderControl(start + index, group))}
          </div>
          <span id={labelId} className="richtext-toolbar-group-label">
            {reference && group.commands.includes('reference-edit') ? referenceLabels[reference.ref.kind] + 'を選択中' : group.label}
          </span>
          {keytipMode?.kind === 'groups' && keytipMode.tab === tab && <ToolbarKeytip keys={group.keys} />}
        </div>
      }) : controls.map((_, index) => renderControl(index))}
    </div> : null
    return { tabStop, content }
  }

  const operations = commandRow(toolbarOperations, toolbarOperations.label, operationIndex, setOperationIndex)
  // The functions tab uses the same edit control for a selected cell or body atom.
  const commandTab: ToolbarTab = activeId === 'functions' && !table && !activeTab.groups
    ? { ...activeTab, commands: ['inline-function', 'block-function', 'formula-edit'] } : activeTab
  const tabCommands = commandRow(commandTab, '本文の書式', commandIndex, setCommandIndex, commandTab)

  const displayTitle = title.trim() || '無題'
  const retainSettings = keytipMode && keytipOrigin.current?.tab.panel === 'document' &&
    keytipOrigin.current.element.closest('.editor-document-settings')
  return <><ToolbarHints tools={tools} tabId={activeId} suspended={!!keytipMode} onKeyDown={cancelMergeOnEscape}>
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
            aria-keyshortcuts={enabled(tab) ? tab.keys?.map(key => `Alt+${key.toUpperCase()}`).join(' ') : undefined}
            tabIndex={tab.id === activeId ? 0 : -1} disabled={!enabled(tab)}
            onMouseDown={event => {
              if (!tab.panel && view && view.dom.contains(view.dom.ownerDocument.activeElement)) event.preventDefault()
            }}
            onClick={() => {
              if (currentMode.current) finishKeytips()
              selectTab(tab)
            }}>{tab.label}
            {keytipMode?.kind === 'tabs' && enabled(tab) && <ToolbarKeytip keys={tab.keys?.map(key => key.toUpperCase())} />}
          </button>)}
        </div>
        {!documentTab && issues.length > 0 && <button type="button" className="richtext-link-repair" aria-haspopup="dialog"
          onMouseDown={event => event.preventDefault()} onClick={() => view && setOverlay({ kind: 'issues', state: view.state })}>リンク先を確認</button>}
      </div>
    </div>
    {keytipMode?.kind === 'picker' && <ToolbarKeytipPicker id={`${id}-keytip-picker`} anchor={keytipMode.anchor}
      label={keytipMode.label} options={keytipMode.options} index={keytipMode.index}
      onChoose={index => choosePickerOption(keytipMode, index)} />}
    <div className="richtext-strip richtext-command-strip" hidden={documentTab} ref={commandStrip}>
      {toolbarTabs.filter(tab => !tab.panel).map(tab => <div key={tab.id} role="tabpanel" id={`${id}-panel-${tab.id}`}
        aria-labelledby={`${id}-tab-${tab.id}`} hidden={tab.id !== activeId}
        tabIndex={tab.id === activeId && tabCommands.tabStop === -1 ? 0 : undefined}>
        {tab.id === activeId && tabCommands.content}
        {tab.id === activeId && tab.id === 'functions' && (!state || (!functionTarget(state) && !editBodyFunction(state))) &&
          <span className="richtext-toolbar-empty">
            {!table && (!state || !canInsertFunction(state, 'block_function')) && '本文の段落内にカーソルを置いてください。'}
            {!table && '関数セルの場合は'}<span>表のデータセルを1つ選択してください。</span>
          </span>}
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
    {overlayCurrent && <ToolbarLinkOverlay key={overlay.kind} request={overlay} issues={issues} canRemove={!!link?.canRemove}
      context={linkContext} onClose={() => setOverlay(null)} onRepair={repair}
      onApply={target => sameClipboardTarget(view, overlay.state) && (target && typeof target === 'object'
        ? applyPickedLink(view, target) : dispatch(linkCommand(target)))} />}
  </ToolbarHints>
    {toolbarTabs.filter(tab => tab.panel === 'document').map(tab =>
      <section key={tab.id} className="editor-document-settings" role="tabpanel" id={`${id}-panel-${tab.id}`}
        aria-labelledby={`${id}-tab-${tab.id}`} hidden={!documentTab}>{(documentTab || retainSettings) && settings}</section>)}
    <div className="editor-body-panel" hidden={documentTab} onKeyDownCapture={cancelMergeOnEscape}>{children}</div>
  </>
}
