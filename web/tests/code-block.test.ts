import assert from 'node:assert/strict'
import { test } from 'node:test'
import { EditorState, type Transaction } from '@codemirror/state'
import { runScopeHandlers, type EditorView } from '@codemirror/view'
import { codeBlockExtensions, codeChange } from '../src/editor/codeBlock.ts'
import { defaultCodeBlockOptions } from '../src/editor/codeBlockOptions.ts'
import { codeLanguage, codeTokens, loadCodeLanguage } from '../src/editor/codeLanguage.ts'
import { documentLink } from '../src/reader/documentLink.ts'

function codeEditor(doc: string, anchor: number, head = anchor, options = defaultCodeBlockOptions) {
  let state = EditorState.create({ doc, selection: { anchor, head }, extensions: codeBlockExtensions(options) })
  const focusModes: (boolean | number | undefined)[] = []
  const view = {
    get state() { return state },
    dispatch(tr: Transaction) { state = tr.state },
    setTabFocusMode(mode?: boolean | number) { focusModes.push(mode) },
  } as EditorView
  return {
    focusModes, tabSize: state.tabSize,
    press(key: string, modifiers: KeyboardEventInit = {}) {
      return runScopeHandlers(view, { type: 'keydown', key, ...modifiers } as KeyboardEvent, 'editor')
    },
    content() {
      const { anchor, head } = state.selection.main
      return [state.doc.toString(), anchor, head]
    },
  }
}

test('Tab indents the current line and Shift-Tab stays in code even at zero indentation', () => {
  const code = codeEditor('ab\tcd\n\tother', 2)
  assert.equal(code.tabSize, 4)
  assert.ok(code.press('Tab'))
  assert.deepEqual(code.content(), ['    ab\tcd\n\tother', 6, 6])
  assert.ok(code.press('Tab', { shiftKey: true }))
  assert.ok(code.press('Tab', { shiftKey: true }))
  assert.deepEqual(code.content(), ['ab\tcd\n\tother', 2, 2])
})

test('Tab preserves backward selections and skips the line starting at the selection end', () => {
  const code = codeEditor('ab\ncd\nef', 6, 1)
  assert.ok(code.press('Tab'))
  assert.deepEqual(code.content(), ['    ab\n    cd\nef', 14, 5])
  assert.ok(code.press('Tab', { shiftKey: true }))
  assert.deepEqual(code.content(), ['ab\ncd\nef', 6, 1])
})

test('a custom tab width controls indentation on empty lines and dedentation of saved tabs', () => {
  const code = codeEditor('\n\tcd\n\tef', 0, 0, { indentWidth: 2 })
  assert.equal(code.tabSize, 2)
  assert.ok(code.press('Tab'))
  assert.deepEqual(code.content(), ['  \n\tcd\n\tef', 2, 2])
  const selected = codeEditor('  \n\tcd\n\tef', 0, 6, { indentWidth: 2 })
  assert.ok(selected.press('Tab', { shiftKey: true }))
  assert.deepEqual(selected.content(), ['\ncd\n\tef', 0, 3])
})

test('Escape requests two seconds of tab focus even with a selection and Ctrl-M cannot toggle it', () => {
  const code = codeEditor('abc', 2, 1)
  assert.equal(code.press('m', { ctrlKey: true }), false)
  assert.ok(code.press('Escape'))
  assert.deepEqual(code.focusModes, [2000])
  assert.deepEqual(code.content(), ['abc', 2, 1])
})

test('Markdown and JavaScript resolve aliases and yield styled ranges without transforming whitespace', async () => {
  assert.equal(codeLanguage('MD')?.name, 'Markdown')
  assert.equal(codeLanguage('js')?.name, 'JavaScript')
  const markdown = await loadCodeLanguage('md')
  assert.ok(markdown)
  const source = '# 表題\r\n\n**文字**  \n\t字下げ\n'
  const tokens = codeTokens(markdown, source)
  assert.ok(tokens.some(token => token.classes.includes('tok-heading')))
  assert.ok(tokens.some(token => token.classes.includes('tok-strong')))
  for (const [i, token] of tokens.entries()) {
    assert.ok(token.to > token.from && token.to <= source.length)
    assert.ok(token.from >= (tokens[i - 1]?.to ?? 0))
  }
  assert.equal(await loadCodeLanguage('私の言語'), null)
})

test('code updates preserve unchanged prefixes, suffixes, and directed-selection offsets', () => {
  assert.equal(codeChange('📚\n文', '📚\n文'), null)
  assert.deepEqual(codeChange('📚\r\n文章\n', '📚\r\n文字\n'), { from: 5, to: 6, insert: '字' })
  assert.deepEqual(codeChange('a\tb', 'a\t追加b'), { from: 2, to: 2, insert: '追加' })
})

test('document links resolve canonical anchors and open only the supported external schemes', () => {
  const key = '01a1cdde-1b0b-7fde-8102-7cfcf0df912f'
  assert.deepEqual(documentLink('sarcdoc:' + key + '#_FbFaMe64-c'), { kind: 'document', key, anchor: '_FbFaMe64-c' })
  assert.deepEqual(documentLink('sarcdoc:' + key), { kind: 'document', key, anchor: null })
  assert.equal(documentLink('sarcdoc:' + key.toUpperCase()), null)
  assert.equal(documentLink('sarcdoc:' + key + '#AAAAAAAAAAB'), null)
  assert.equal(documentLink('file:///path'), null)
  assert.equal(documentLink('https://host/\nother'), null)
  assert.equal(documentLink('https://example.com/path#part')?.kind, 'external')
})
