import { Plugin, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { parseLinkSource, resolveLink, type LinkSource, type ResolvedLink } from '../reader/linkService.ts'
import { applyLinkPaste, linkPasteHandler, pasteUnlinkedLabel, type LinkPasteHandler } from './editorLinkPaste.ts'
import { tableRange } from './tableSelection.ts'
import { schema, unmarkedInline } from './schema.ts'
import { cellAtPosition } from './tableModel.ts'
import { canCopyFunctions, copyFunctionValues, handleFunctionDrop, replaceSelectedFunctions } from './functionClipboard.ts'
import { inlineCellSlice, rejectedTableSlice } from './tableClipboard.ts'
import type { ClipboardOperation } from './editorMenuConfig.ts'
import type { TableAxis, TableAxisActions, TableAxisTarget } from './tableAxisActions.ts'

export type AxisClipboardTarget = { axis: TableAxis; target: TableAxisTarget }
type Request = {
  operation: ClipboardOperation
  state: EditorState
  axis?: AxisClipboardTarget
  retry?: boolean
  controller?: AbortController
}
type Payload = { html: string; text: string }
type ResolveLink = (source: LinkSource, signal: AbortSignal) => Promise<ResolvedLink>

const clipboards = new WeakMap<EditorView, EditorClipboard>()
const plainPastes = new WeakMap<EditorView, boolean>()

function partialRectangle(state: EditorState) {
  const { selection } = state
  return !!tableRange(selection)?.area.rect.partial.length
}

export const editorClipboardGuard = new Plugin({
  view(view) {
    // Observe each view update so a selection change and return cannot be batched away by React.
    return {
      update: () => clipboards.get(view)?.checkTarget(),
      destroy() {
        clipboards.get(view)?.cancel()
        clipboards.delete(view)
        plainPastes.delete(view)
      },
    }
  },
  props: {
    transformCopied: copyFunctionValues,
    handleDrop: handleFunctionDrop,
    handleKeyDown(view, event) {
      if (event.isComposing || !['Backspace', 'Delete'].includes(event.key)) return false
      const tr = replaceSelectedFunctions(view.state)
      if (!tr) return false
      view.dispatch(tr.scrollIntoView())
      return true
    },
    handleTextInput(view) {
      // The atom itself is read-only. Typing must never splice text into its expression.
      const { selection } = view.state
      return selection.$from.parent.type === schema.nodes.function_cell ||
        !!tableRange(selection)?.area.rect.cells.some(s => s.cell.type === schema.nodes.function_cell)
    },
    transformPasted(slice, view, plain) {
      plainPastes.set(view, plain)
      return slice
    },
    handlePaste(view, event, slice) {
      const plain = plainPastes.get(view)
      plainPastes.delete(view)
      // Unsupported HTML can parse to an empty slice and erase selected contents.
      const rectangle = tableRange(view.state.selection)
      if (slice.size <= 0 || rectangle?.area.rect.partial.length) return true
      const { state } = view
      const { $from, $to } = state.selection
      const fromCell = cellAtPosition($from), toCell = cellAtPosition($to)
      // A text range crossing an unrelated cell boundary has no valid cell slice.
      if (!rectangle && (fromCell || toCell) && fromCell?.slot !== toCell?.slot) return true
      const cellTarget = rectangle || fromCell
      const inline = cellTarget ? inlineCellSlice(slice) : null
      if (inline && (inline === rejectedTableSlice || !inline.size)) return true
      const overwrite = inline && replaceSelectedFunctions(state, inline)
      if (overwrite) {
        view.dispatch(overwrite.setMeta('paste', true).setMeta('uiEvent', 'paste').scrollIntoView())
        return true
      }
      // An inline image or reference cannot be fitted into a heading, caption or code block.
      if ($from.sameParent($to) && $from.parent.isTextblock &&
          !$from.parent.type.contentMatch.matchType(schema.nodes.inline_image)) {
        let atom = false
        slice.content.descendants(node => { if (unmarkedInline(node)) atom = true })
        if (atom) return true
      }
      const data = event.clipboardData
      if (plain === false && data && !data.getData('text/html') &&
          clipboards.get(view)?.pasteLink(data.getData('text/plain'))) return true
      if (rectangle && inline) {
        const tr = state.tr.setSelection(rectangle).replaceSelection(inline)
        if (tr.docChanged) view.dispatch(tr.setMeta('paste', true).setMeta('uiEvent', 'paste').scrollIntoView())
        return true
      }
      return false
    },
  },
})

export function sameClipboardTarget(view: EditorView, state: EditorState) {
  return !view.isDestroyed && view.state.doc === state.doc && view.state.selection.eq(state.selection)
}

function isWrite(operation: ClipboardOperation) {
  return operation === 'copy' || operation === 'cut'
}

function nativeEvent(operation: ClipboardOperation) {
  return operation === 'paste-plain' ? 'paste' : operation
}

function fallbackHint(operation: ClipboardOperation) {
  const key = { copy: 'C', cut: 'X', paste: 'V', 'paste-plain': 'V' }[operation]
  const action = { copy: 'コピー', cut: '切り取り', paste: '貼り付け', 'paste-plain': '書式なし貼り付け' }[operation]
  return `${action}するには Ctrl+${key}（Macでは ⌘+${key}）を押してください。Escで取り消せます。`
}

async function readClipboard(plain: boolean): Promise<Payload> {
  const clipboard = navigator.clipboard
  if (plain && !clipboard.read) return { html: '', text: await clipboard.readText() }
  const items = await clipboard.read()
  if (!plain) {
    const rich = items.find(item => item.types.includes('text/html'))
    if (rich) {
      const html = await (await rich.getType('text/html')).text()
      if (html) return { html, text: '' }
    }
  }
  const item = items.find(item => item.types.includes('text/plain'))
  return { html: '', text: item ? await (await item.getType('text/plain')).text() : '' }
}

export class EditorClipboard {
  private view: EditorView
  private actions: TableAxisActions
  private notice: (message: string) => void
  private resolve: ResolveLink
  private pending: Request | null = null

  constructor(view: EditorView, actions: TableAxisActions, notice: (message: string) => void, resolve: ResolveLink = resolveLink) {
    this.view = view
    this.actions = actions
    this.notice = notice
    this.resolve = resolve
    clipboards.set(view, this)
  }

  cancel() {
    const controller = this.pending?.controller
    this.pending = null
    controller?.abort()
    this.notice('')
  }

  checkTarget() {
    if (this.pending && !sameClipboardTarget(this.view, this.pending.state)) this.cancel()
  }

  private current(request: Request) {
    this.checkTarget()
    return this.pending === request
  }

  private serialize(request: Request): Payload | null {
    const { state, axis } = request
    const slice = axis ? this.actions.copy(this.view, axis.target, axis.axis, request.operation === 'cut') :
      state.selection.empty ? null : (tableRange(state.selection) ?? state.selection).content()
    // A rectangle crossing a merged cell deliberately has an empty slice.
    if (!slice || slice.size <= 0) { this.cancel(); return null }
    if (!canCopyFunctions(slice, this.view)) {
      this.cancel()
      this.notice('関数セルの計算結果を表示してから、もう一度お試しください。')
      return null
    }
    const { dom, text } = this.view.serializeForClipboard(slice)
    return { html: dom.innerHTML, text }
  }

  private finishWrite(request: Request) {
    if (!this.current(request)) return
    this.cancel()
    if (request.operation !== 'cut') return
    if (request.axis) this.actions.remove(this.view, request.axis.target, request.axis.axis)
    else {
      const { state } = this.view
      const tr = replaceSelectedFunctions(state) ?? state.tr.setSelection(tableRange(state.selection) ?? state.selection).deleteSelection()
      this.view.dispatch(tr.scrollIntoView().setMeta('uiEvent', 'cut'))
    }
  }

  pasteLink(text: string) {
    const handler = linkPasteHandler(this.view.state.selection)
    if (!handler) return false
    const source = parseLinkSource(text, globalThis.location?.origin ?? '')
    if (!source) return false
    this.cancel()
    const controller = new AbortController()
    const request = this.pending = { operation: 'paste', state: this.view.state, controller }
    void this.resolvePaste(request, source, controller.signal, handler, text)
    return true
  }

  private async resolvePaste(request: Request, source: LinkSource, signal: AbortSignal,
    handler: LinkPasteHandler, text: string) {
    let link: ResolvedLink
    try {
      link = await this.resolve(source, signal)
    } catch {
      if (!this.current(request)) return
      this.pending = null
      pasteUnlinkedLabel(this.view, text)
      this.notice('リンク先を確認できませんでした。')
      return
    }
    if (!this.current(request)) return
    this.pending = null
    applyLinkPaste(this.view, handler, { href: link.href, label: link.label || text })
  }

  private finishPaste(request: Request, data: Payload, event?: ClipboardEvent) {
    if (!this.current(request)) return
    this.cancel()
    if (request.axis) {
      // Empty HTML is an invalid clipboard line. Only the blank insertion
      // command calls insert without the HTML argument.
      this.actions.insert(this.view, request.axis.target, request.axis.axis, data.html)
      return
    }
    if (partialRectangle(this.view.state)) return
    const plain = request.operation === 'paste-plain'
    if (!plain && data.html) {
      this.view.pasteHTML(data.html, event)
    } else if (data.text) {
      // ProseMirror treats pasteText as explicit plain paste, even for the regular menu item.
      if (plain || !this.pasteLink(data.text)) this.view.pasteText(data.text, event)
    }
  }

  async run(operation: ClipboardOperation, axis?: AxisClipboardTarget) {
    this.cancel()
    const request: Request = { operation, axis, state: this.view.state }
    this.pending = request
    if (isWrite(operation)) {
      const data = this.serialize(request)
      if (!data) return
      try {
        await navigator.clipboard.write([new ClipboardItem({
          'text/html': new Blob([data.html], { type: 'text/html' }),
          'text/plain': new Blob([data.text], { type: 'text/plain' }),
        })])
      } catch {
        if (this.current(request)) this.notice(fallbackHint(operation))
        return
      }
      this.finishWrite(request)
    } else {
      let data: Payload
      try {
        data = await readClipboard(operation === 'paste-plain')
      } catch {
        if (this.current(request)) {
          request.retry = true
          this.notice(fallbackHint(operation))
        }
        return
      }
      this.finishPaste(request, data)
    }
  }

  handleNative(event: ClipboardEvent) {
    this.checkTarget()
    // A fresh native paste supersedes clipboard reads and resolutions. A failed
    // menu read is the exception because it asked the user for a keyboard retry.
    if (this.pending && (nativeEvent(this.pending.operation) !== event.type ||
        (event.type === 'paste' && !this.pending.retry))) this.cancel()
    const request = this.pending
    if (event.type === 'paste' && !request) return // Includes the editor's native plain-paste shortcut.
    const data = event.clipboardData
    event.preventDefault()
    event.stopImmediatePropagation()
    if (!data) {
      this.notice('クリップボードを利用できませんでした。')
      return
    }
    if (request && event.type === 'paste') {
      this.finishPaste(request, { html: data.getData('text/html'), text: data.getData('text/plain') }, event)
      return
    }

    const write = request ?? { state: this.view.state, operation: event.type === 'copy' ? 'copy' : 'cut' }
    this.pending = write
    const payload = this.serialize(write)
    if (!payload) return
    try {
      data.setData('text/html', payload.html)
      data.setData('text/plain', payload.text)
      if (!data.types.includes('text/plain') || data.getData('text/html') !== payload.html ||
          data.getData('text/plain') !== payload.text) throw new Error('Clipboard rejected the data')
    } catch {
      this.notice(fallbackHint(write.operation))
      return
    }
    this.finishWrite(write)
  }
}
