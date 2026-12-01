import assert from 'node:assert/strict'
import { test } from 'node:test'
import { codeChange } from '../src/editor/codeBlock.ts'
import { codeLanguage, codeTokens, loadCodeLanguage } from '../src/editor/codeLanguage.ts'
import { documentLink } from '../src/reader/documentLink.ts'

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
