import { Plugin, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { TableRangeSelection } from './tableSelection.ts'
import type { ClipboardOperation } from './editorMenuConfig.ts'
import type { TableAxis, TableAxisActions, TableAxisTarget } from './tableAxisActions.ts'

export type AxisClipboardTarget = { axis: TableAxis; target: TableAxisTarget }
type Request = { operation: ClipboardOperation; state: EditorState; axis?: AxisClipboardTarget }
type Payload = { html: string; text: string }

// Even nonempty HTML (for example an unsupported image) can parse to an empty
// slice. Consume it before a default paste can replace the selected contents.
export const editorClipboardGuard = new Plugin({
  props: {
    handlePaste(view, _event, slice) {
      return slice.size <= 0 || (view.state.selection instanceof TableRangeSelection && !view.state.selection.content().size)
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
  private pending: Request | null = null

  constructor(view: EditorView, actions: TableAxisActions, notice: (message: string) => void) {
    this.view = view
    this.actions = actions
    this.notice = notice
  }

  cancel() {
    this.pending = null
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
      state.selection.empty ? null : state.selection.content()
    // A rectangle crossing a merged cell deliberately has an empty slice.
    if (!slice || slice.size <= 0) return null
    const { dom, text } = this.view.serializeForClipboard(slice)
    return { html: dom.innerHTML, text }
  }

  private finishWrite(request: Request) {
    if (!this.current(request)) return
    this.cancel()
    if (request.operation !== 'cut') return
    if (request.axis) this.actions.remove(this.view, request.axis.target, request.axis.axis)
    else this.view.dispatch(this.view.state.tr.deleteSelection().scrollIntoView().setMeta('uiEvent', 'cut'))
  }

  private finishPaste(request: Request, data: Payload, event?: ClipboardEvent) {
    if (!this.current(request)) return
    this.cancel()
    if (request.axis) {
      // Empty HTML is an invalid clipboard line. Only the blank insertion
      // command calls insert without the HTML argument.
      this.actions.insert(this.view, request.axis.target, request.axis.axis, data.html)
    } else if (request.operation !== 'paste-plain' && data.html) {
      this.view.pasteHTML(data.html, event)
    } else if (data.text) {
      this.view.pasteText(data.text, event)
    }
  }

  async run(operation: ClipboardOperation, axis?: AxisClipboardTarget) {
    this.cancel()
    const request = this.pending = { operation, axis, state: this.view.state }
    if (isWrite(operation)) {
      const data = this.serialize(request)
      if (!data) { this.cancel(); return }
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
        if (this.current(request)) this.notice(fallbackHint(operation))
        return
      }
      this.finishPaste(request, data)
    }
  }

  handleNative(event: ClipboardEvent) {
    this.checkTarget()
    if (this.pending && nativeEvent(this.pending.operation) !== event.type) this.cancel()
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
    if (!payload) { this.cancel(); return }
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
