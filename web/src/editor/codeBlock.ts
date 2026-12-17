import { defaultKeymap, indentWithTab, temporarilySetTabFocusMode, toggleTabFocusMode } from '@codemirror/commands'
import { indentUnit, syntaxHighlighting } from '@codemirror/language'
import { Compartment, EditorSelection, EditorState as CodeState, Prec } from '@codemirror/state'
import { EditorView as CodeView, keymap, type ViewUpdate } from '@codemirror/view'
import { exitCode } from 'prosemirror-commands'
import { redo, undo } from 'prosemirror-history'
import type { Node as DocumentNode } from 'prosemirror-model'
import { Selection, TextSelection, type Command } from 'prosemirror-state'
import type { EditorView, NodeView, NodeViewConstructor } from 'prosemirror-view'
import type { MenuItem } from '../reader/contextMenuTypes.ts'
import { deleteBlock } from './blockDeletion.ts'
import { defaultCodeBlockOptions, type CodeBlockOptions } from './codeBlockOptions.ts'
import { codeHighlighter, codeLanguage, languageChoices, loadCodeLanguage } from './codeLanguage.ts'
import { hitsTextRange } from './editorCoordinates.ts'

type CodeMenuContext = { pos: number; trigger: HTMLElement; items: MenuItem[]; prepare: () => void }

const codeViews = new WeakMap<Element, CodeBlockView>()
const clipboardActions = [
  { id: 'copy', label: 'コピー', shortcut: 'C' },
  { id: 'cut', label: '切り取り', shortcut: 'X' },
  { id: 'paste', label: '貼り付け', shortcut: 'V' },
] as const
type ClipboardAction = typeof clipboardActions[number]

export function codeMenuContext(element: Element, x: number, y: number, keyboard: boolean): CodeMenuContext | null {
  const block = element.closest('.sousarc-code')
  if (!block || element.closest('select')) return null
  return codeViews.get(block)?.menuContext(element, x, y, keyboard) ?? null
}

/** 更新された範囲だけを置き換え、変更前後のカーソル位置とIMEの入力範囲を維持する。 */
export function codeChange(before: string, after: string) {
  if (before === after) return null
  let from = 0
  let oldEnd = before.length, newEnd = after.length
  while (from < oldEnd && from < newEnd && before[from] === after[from]) from++
  while (oldEnd > from && newEnd > from && before[oldEnd - 1] === after[newEnd - 1]) { oldEnd--; newEnd-- }
  return { from, to: oldEnd, insert: after.slice(from, newEnd) }
}

const codeKeymap = keymap.of([
  indentWithTab,
  // Esc also works with a selection. Ctrl-M must not enable permanent tab focus.
  { key: 'Escape', run: temporarilySetTabFocusMode },
  ...defaultKeymap.filter(binding => binding.run !== toggleTabFocusMode),
])

export function codeBlockExtensions({ indentWidth }: CodeBlockOptions) {
  return [CodeState.tabSize.of(indentWidth), indentUnit.of(' '.repeat(indentWidth)), codeKeymap]
}

class CodeBlockView implements NodeView {
  readonly dom: HTMLElement
  private readonly cm: CodeView
  private readonly selector: HTMLSelectElement
  private readonly syntax = new Compartment()
  private readonly listeners = new AbortController()
  private backspaceKeydown: KeyboardEvent | null = null
  private clipboardRequest = 0
  private clipboardNotice?: HTMLElement
  private updating = false
  private destroyed = false
  private node: DocumentNode
  private readonly outer: EditorView
  private readonly getPos: () => number | undefined

  constructor(node: DocumentNode, outer: EditorView, getPos: () => number | undefined, options: CodeBlockOptions) {
    this.node = node
    this.outer = outer
    this.getPos = getPos
    const owner = outer.dom.ownerDocument
    this.dom = owner.createElement('div')
    this.dom.className = 'sousarc-code'
    const bar = this.dom.appendChild(owner.createElement('div'))
    bar.className = 'code-language'
    this.selector = bar.appendChild(owner.createElement('select'))
    this.selector.setAttribute('aria-label', 'コードブロックの言語')
    this.selector.add(new Option('プレーンテキスト', 'plaintext'))
    for (const language of languageChoices) this.selector.add(new Option(language.name, language.name.toLowerCase()))
    this.selector.onchange = () => {
      const pos = this.getPos()
      if (pos === undefined) return
      this.outer.dispatch(this.outer.state.tr.setNodeMarkup(pos, undefined, { ...this.node.attrs, language: this.selector.value }))
      this.cm.focus()
    }
    const run = (command: Command) => command(this.outer.state, this.outer.dispatch, this.outer)
    this.cm = new CodeView({
      parent: this.dom,
      state: CodeState.create({ doc: node.textContent, extensions: [
        this.syntax.of([]), syntaxHighlighting(codeHighlighter),
        CodeState.lineSeparator.of('\n'), CodeView.lineWrapping,
        CodeView.contentAttributes.of({
          'aria-label': 'コードブロックの本文', spellcheck: 'false',
          'aria-description': 'Tab で字下げし、Shift+Tab で戻します。Esc の直後に Tab または Shift+Tab でコード欄を離れます。',
        }),
        Prec.highest(CodeView.domEventHandlers({
          keydown: event => {
            if (event.isComposing || event.altKey || !(event.metaKey || event.ctrlKey)) return false
            const key = event.key.toLowerCase()
            if (key !== 'z' && key !== 'y') return false
            // Keyboard layouts may emit the same letter for Ctrl+Z and Ctrl+Shift+Z.
            event.preventDefault()
            run(key === 'y' || event.shiftKey ? redo : undo)
            return true
          },
          beforeinput: event => {
            if (event.inputType !== 'historyUndo' && event.inputType !== 'historyRedo') return false
            event.preventDefault()
            run(event.inputType === 'historyUndo' ? undo : redo)
            return true
          },
        })),
        keymap.of([
          { key: 'ArrowLeft', run: () => this.escape(-1, false) }, { key: 'ArrowRight', run: () => this.escape(1, false) },
          { key: 'ArrowUp', run: () => this.escape(-1, true) }, { key: 'ArrowDown', run: () => this.escape(1, true) },
          { key: 'Mod-Enter', run: () => { if (!run(exitCode)) return false; this.outer.focus(); return true } },
        ]),
        codeBlockExtensions(options),
        CodeView.updateListener.of(update => this.forward(update)),
      ] }),
    })
    codeViews.set(this.dom, this)
    // Capture before CodeMirror can finish a composition or synthesize a key from beforeinput.
    const content = this.cm.contentDOM
    const capture = { capture: true, signal: this.listeners.signal }
    const resetTabFocus = () => this.cm.setTabFocusMode(false)
    content.addEventListener('focus', () => owner.addEventListener('pointerdown', resetTabFocus, capture), capture)
    content.addEventListener('compositionstart', resetTabFocus, capture)
    content.addEventListener('keydown', event => {
      this.clearClipboardNotice()
      if (event.isComposing || event.keyCode === 229 || this.cm.compositionStarted) {
        resetTabFocus()
        // Leave these keys to the IME without invoking CodeMirror's keymap.
        if (event.key === 'Tab' || event.key === 'Escape') event.stopImmediatePropagation()
      }
      if (event.key !== 'Backspace' || 'synthetic' in event) return
      this.backspaceKeydown = event
      if (event.keyCode === 229 || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
      this.deleteEmpty(event)
    }, capture)
    content.addEventListener('beforeinput', event => {
      resetTabFocus()
      if (event.inputType !== 'deleteContentBackward') return
      const keydown = this.backspaceKeydown
      this.backspaceKeydown = null
      if (event.isComposing || this.cm.compositionStarted || keydown?.isComposing || keydown?.keyCode === 229) return
      // The same press may have just removed the last character inside CodeMirror.
      if (keydown?.defaultPrevented) {
        event.preventDefault()
        return
      }
      this.deleteEmpty(event)
    }, capture)
    content.addEventListener('keyup', () => { this.backspaceKeydown = null }, capture)
    content.addEventListener('blur', () => {
      owner.removeEventListener('pointerdown', resetTabFocus, capture)
      resetTabFocus()
      this.backspaceKeydown = null
      this.clipboardRequest++
      this.clearClipboardNotice()
    }, capture)
    this.configureLanguage(node.attrs.language)
  }

  private blockPos() {
    if (this.destroyed || this.outer.isDestroyed || !this.outer.editable || !this.dom.isConnected) return undefined
    const pos = this.getPos()
    return pos !== undefined && this.outer.state.doc.nodeAt(pos) === this.node ? pos : undefined
  }

  private deleteEmpty(event: KeyboardEvent | InputEvent) {
    if (event.defaultPrevented || !event.cancelable || event.isComposing || this.cm.compositionStarted ||
        this.cm.state.doc.length !== 0 || this.node.content.size !== 0) return
    const pos = this.blockPos()
    if (pos !== undefined && deleteBlock(this.outer, pos)) event.preventDefault()
  }

  private hitsSelection(element: Element, x: number, y: number) {
    const { from, to, empty } = this.cm.state.selection.main
    return !empty && this.cm.contentDOM.contains(element) &&
      hitsTextRange(element, this.cm.domAtPos(from, 1), this.cm.domAtPos(to, -1), x, y)
  }

  menuContext(element: Element, x: number, y: number, keyboard: boolean): CodeMenuContext | null {
    const pos = this.blockPos()
    if (pos === undefined || this.cm.compositionStarted) return null
    const trigger = this.cm.contentDOM
    const outerDoc = this.outer.state.doc
    const { doc, selection: original } = this.cm.state
    const selection = keyboard || this.hitsSelection(element, x, y)
      ? original : EditorSelection.single(this.cm.posAtCoords({ x, y }, false) ?? original.main.head)
    const current = (expected: EditorSelection) => this.blockPos() === pos && !this.cm.compositionStarted &&
      this.outer.state.doc === outerDoc && this.cm.state.doc === doc && this.cm.state.selection.eq(expected)
    return {
      pos, trigger,
      prepare: () => {
        if (!current(original)) return
        this.clipboardRequest++
        this.clearClipboardNotice()
        if (!original.eq(selection)) this.cm.dispatch({ selection })
      },
      items: clipboardActions.map(action => ({
        kind: 'action', id: action.id, label: action.label,
        disabled: action.id !== 'paste' && selection.main.empty,
        run: () => {
          if (current(selection)) void this.runClipboard(action, () => current(selection))
        },
      })),
    }
  }

  private clearClipboardNotice() {
    this.clipboardNotice?.remove()
    this.clipboardNotice = undefined
  }

  private async runClipboard(action: ClipboardAction, current: () => boolean) {
    const { id, label, shortcut } = action
    const { doc, selection } = this.cm.state
    if (id !== 'paste' && selection.main.empty) return
    this.cm.focus()
    this.clearClipboardNotice()
    const request = ++this.clipboardRequest
    const active = () => request === this.clipboardRequest && this.cm.hasFocus && current()
    let replacement = ''
    try {
      const clipboard = this.dom.ownerDocument.defaultView?.navigator.clipboard
      if (!clipboard) throw new Error('Clipboard unavailable')
      if (id === 'paste') replacement = (await clipboard.readText()).replace(/\r\n?/g, '\n')
      else await clipboard.writeText(doc.sliceString(selection.main.from, selection.main.to))
    } catch {
      if (active()) {
        const notice = this.clipboardNotice = this.dom.ownerDocument.createElement('div')
        notice.className = 'editor-clipboard-notice'
        notice.setAttribute('role', 'status')
        this.dom.appendChild(notice)
        notice.textContent = `クリップボードを利用できませんでした。${label}するには Ctrl+${shortcut}（Macでは ⌘+${shortcut}）を押してください。`
      }
      return
    }
    if (active() && (id === 'cut' || replacement)) {
      this.cm.dispatch({ ...this.cm.state.replaceSelection(replacement),
        userEvent: id === 'cut' ? 'delete.cut' : 'input.paste', scrollIntoView: true })
    }
  }

  private configureLanguage(label: string) {
    this.dom.dataset.language = label
    this.selector.querySelector('option[data-unknown]')?.remove()
    const known = codeLanguage(label)
    if (!known && label !== 'plaintext') {
      const option = new Option(label, label)
      option.dataset.unknown = ''
      this.selector.add(option)
    }
    this.selector.value = known?.name.toLowerCase() ?? label
    this.cm.dispatch({ effects: this.syntax.reconfigure([]) })
    void loadCodeLanguage(label).then(support => {
      if (support && !this.destroyed && this.node.attrs.language === label) {
        this.cm.dispatch({ effects: this.syntax.reconfigure(support) })
      }
    }).catch(() => { /* 元の言語名とテキストで編集を続ける。 */ })
  }

  private forward(update: ViewUpdate) {
    if (update.docChanged || !update.state.selection.eq(update.startState.selection)) this.clipboardRequest++
    if (this.updating || (!update.docChanged && !(update.view.hasFocus && (update.selectionSet || update.focusChanged)))) return
    const pos = this.getPos()
    if (pos === undefined) return
    const start = pos + 1
    const tr = this.outer.state.tr
    update.changes.iterChanges((from, to, fromNew, _toNew, inserted) => {
      tr.insertText(inserted.toString(), start + fromNew, start + fromNew + to - from)
    })
    const { anchor, head } = update.state.selection.main
    const selection = TextSelection.create(tr.doc, start + anchor, start + head)
    if (!tr.docChanged && selection.eq(tr.selection)) return
    tr.setSelection(selection)
    this.updating = true
    try { this.outer.dispatch(tr) } finally { this.updating = false }
  }

  private escape(dir: -1 | 1, vertical: boolean) {
    const { state } = this.cm
    const selection = state.selection.main
    if (!selection.empty || this.cm.compositionStarted) return false
    const edge = dir < 0 ? 0 : state.doc.length
    if (vertical) {
      const line = state.doc.lineAt(selection.head)
      if ((dir < 0 ? line.from : line.to) !== edge) return false
      // A wrap can put the same offset on two rows. The caret's association
      // picks its row, and the document endpoint picks the row we can leave.
      const caret = this.cm.coordsAtPos(selection.head, selection.assoc || 1)
      const boundary = this.cm.coordsAtPos(edge, dir < 0 ? 1 : -1)
      if (!caret || !boundary || caret.bottom <= boundary.top || boundary.bottom <= caret.top) return false
    } else if (selection.head !== edge) return false
    const pos = this.getPos()
    if (pos === undefined) return false
    const end = pos + this.node.nodeSize
    const next = Selection.near(this.outer.state.doc.resolve(dir < 0 ? pos : end), dir)
    if (next.from > pos && next.to < end) return false
    this.outer.dispatch(this.outer.state.tr.setSelection(next).scrollIntoView())
    this.outer.focus()
    return true
  }

  update(next: DocumentNode) {
    if (next.type !== this.node.type) return false
    const languageChanged = next.attrs.language !== this.node.attrs.language
    this.node = next
    if (!this.updating) {
      const changes = codeChange(this.cm.state.doc.toString(), next.textContent)
      this.updating = true
      try {
        if (changes) {
          // A single diff spans multiple indented lines. Restore both history
          // endpoints instead of mapping positions through that replacement.
          const { $anchor, $head } = this.outer.state.selection
          const selection = $anchor.parent === next && $head.parent === next
            ? EditorSelection.single($anchor.parentOffset, $head.parentOffset) : undefined
          this.cm.dispatch({ changes, selection })
        }
        if (languageChanged) this.configureLanguage(next.attrs.language)
      } finally { this.updating = false }
    }
    return true
  }

  setSelection(anchor: number, head: number) {
    if (this.updating) return
    this.updating = true
    try {
      this.cm.dispatch({ selection: EditorSelection.single(anchor, head) })
      this.cm.focus()
    } finally { this.updating = false }
  }
  stopEvent() { return true }
  ignoreMutation() { return true }
  destroy() {
    this.destroyed = true
    this.listeners.abort()
    codeViews.delete(this.dom)
    this.cm.destroy()
  }
}

export function createCodeBlockView(options: CodeBlockOptions): NodeViewConstructor {
  return (node, view, getPos) => new CodeBlockView(node, view, getPos, options)
}

export const codeBlockView = createCodeBlockView(defaultCodeBlockOptions)

function enterCode(direction: 'left' | 'right' | 'up' | 'down'): Command {
  return (state, dispatch, view) => {
    if (!view || !state.selection.empty || !view.endOfTextblock(direction)) return false
    const dir = direction === 'left' || direction === 'up' ? -1 : 1
    const { $head } = state.selection
    if (!$head.depth) return false
    const pos = dir < 0 ? $head.before() : $head.after()
    const next = Selection.near(state.doc.resolve(pos), dir)
    if (next.$head.parent.type.name !== 'code_block') return false
    dispatch?.(state.tr.setSelection(next).scrollIntoView())
    return true
  }
}

export const codeBlockArrowKeys = {
  ArrowLeft: enterCode('left'), ArrowRight: enterCode('right'),
  ArrowUp: enterCode('up'), ArrowDown: enterCode('down'),
}
