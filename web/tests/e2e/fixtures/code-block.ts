import { EditorView as CodeView } from '@codemirror/view'
import { EditorView } from 'prosemirror-view'
import { createElement } from 'react'
import { createRoot } from 'react-dom/client'
import { CodeBlock } from '../../../src/editor/CodeBlock.tsx'
import { codeBlockView, codeMenuContext, createCodeBlockView } from '../../../src/editor/codeBlock.ts'
import { newKey } from '../../../src/editor/schema.ts'
import { createEditorState } from '../../../src/editor/state.ts'
import '../../../src/editor/codeBlock.css'

const params = new URL(location.href).searchParams
const input = params.get('blocks')
const blocks: string[] = input ? JSON.parse(input) : ['']
const options = params.has('width') ? { indentWidth: Number(params.get('width')) } : undefined
if (options) {
  const reader = document.body.appendChild(document.createElement('article'))
  createRoot(reader).render(createElement(CodeBlock, { language: 'markdown', text: blocks[0], options }))
}
const view = new EditorView(document.querySelector('#editor'), {
  nodeViews: { code_block: options ? createCodeBlockView(options) : codeBlockView },
  state: createEditorState({ schema_version: 9, 'doc-root': {
    type: 'section', anchor: newKey(), heading: { level: 1, title: 'Title' }, children: [
      { type: 'paragraph', key: newKey(), children: [{ type: 'text', key: newKey(), text: 'Before' }] },
      ...blocks.map(text => ({ type: 'code_block' as const, key: newKey(), language: 'markdown', text })),
      { type: 'paragraph', key: newKey(), children: [{ type: 'text', key: newKey(), text: 'After' }] },
    ],
  } }),
})

function codeView() {
  return CodeView.findFromDOM(view.dom.querySelector<HTMLElement>('.cm-editor')!)!
}

let menu: ReturnType<typeof codeMenuContext>
const fixture = {
  select(anchor: number, head = anchor) {
    const cm = codeView()
    cm.focus()
    cm.dispatch({ selection: { anchor, head } })
  },
  selection() {
    const { anchor, head } = codeView().state.selection.main
    return [anchor, head]
  },
  language() {
    return view.state.doc.firstChild!.child(2).attrs.language as string
  },
  document() {
    const blocks: [string, string][] = []
    view.state.doc.firstChild!.forEach(node => blocks.push([node.type.name, node.textContent]))
    return blocks
  },
  inspect(selector: string, offset?: number, keyboard = false) {
    const element = view.dom.querySelector(selector)!
    const rect = offset === undefined ? element.getBoundingClientRect() : codeView().coordsAtPos(offset)!
    menu = codeMenuContext(element, rect.left, (rect.top + rect.bottom) / 2, keyboard)
    if (!menu) return null
    return { pos: menu.pos, trigger: menu.trigger === codeView().contentDOM,
      items: menu.items.flatMap(item => item.kind === 'action' ? [[item.id, item.label, item.disabled]] : []) }
  },
  prepare() { menu!.prepare() },
  run(id: string) {
    const item = menu?.items.find(item => item.kind === 'action' && item.id === id)
    if (item?.kind === 'action') item.run()
  },
  destroy() {
    const target = codeView().contentDOM
    view.destroy()
    return codeMenuContext(target, 0, 0, true)
  },
}

declare global {
  interface Window { codeBlockFixture: typeof fixture }
}
window.codeBlockFixture = fixture
