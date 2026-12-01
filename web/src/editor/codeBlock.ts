import { defaultKeymap } from '@codemirror/commands'
import { syntaxHighlighting } from '@codemirror/language'
import { Compartment, EditorSelection, EditorState as CodeState, Prec } from '@codemirror/state'
import { EditorView as CodeView, keymap, type ViewUpdate } from '@codemirror/view'
import { exitCode } from 'prosemirror-commands'
import { redo, undo } from 'prosemirror-history'
import type { Node as DocumentNode } from 'prosemirror-model'
import { Selection, TextSelection, type Command } from 'prosemirror-state'
import type { EditorView, NodeView, NodeViewConstructor } from 'prosemirror-view'
import { codeHighlighter, codeLanguage, languageChoices, loadCodeLanguage } from './codeLanguage.ts'

/** 更新された範囲だけを置き換え、変更前後のカーソル位置とIMEの入力範囲を維持する。 */
export function codeChange(before: string, after: string) {
  if (before === after) return null
  let from = 0
  let oldEnd = before.length, newEnd = after.length
  while (from < oldEnd && from < newEnd && before[from] === after[from]) from++
  while (oldEnd > from && newEnd > from && before[oldEnd - 1] === after[newEnd - 1]) { oldEnd--; newEnd-- }
  return { from, to: oldEnd, insert: after.slice(from, newEnd) }
}

class CodeBlockView implements NodeView {
  readonly dom: HTMLElement
  private readonly cm: CodeView
  private readonly selector: HTMLSelectElement
  private readonly syntax = new Compartment()
  private updating = false
  private destroyed = false
  private node: DocumentNode
  private readonly outer: EditorView
  private readonly getPos: () => number | undefined

  constructor(node: DocumentNode, outer: EditorView, getPos: () => number | undefined) {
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
        CodeView.contentAttributes.of({ 'aria-label': 'コードブロックの本文', spellcheck: 'false' }),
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
          ...defaultKeymap,
        ]),
        CodeView.updateListener.of(update => this.forward(update)),
      ] }),
    })
    this.configureLanguage(node.attrs.language)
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
    if (!selection.empty || this.cm.composing) return false
    const line = state.doc.lineAt(selection.head)
    const edge = vertical ? (dir < 0 ? line.from : line.to) : selection.head
    if (edge !== (dir < 0 ? 0 : state.doc.length)) return false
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
        if (changes) this.cm.dispatch({ changes })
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
  destroy() { this.destroyed = true; this.cm.destroy() }
}

export const codeBlockView: NodeViewConstructor = (node, view, getPos) => new CodeBlockView(node, view, getPos)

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
