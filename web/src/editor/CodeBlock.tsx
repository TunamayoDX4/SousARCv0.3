import { Fragment, useEffect, useState, type ReactNode } from 'react'
import { defaultCodeBlockOptions, type CodeBlockOptions } from './codeBlockOptions.ts'
import type { CodeToken } from './codeLanguage'
import './codeBlock.css'

function renderCode(source: string, tokens: CodeToken[]): ReactNode {
  let offset = 0
  return <>{tokens.map(({ from, to, classes }) => {
    const gap = source.slice(offset, from)
    offset = to
    return <Fragment key={from}>{gap}<span className={classes}>{source.slice(from, to)}</span></Fragment>
  })}{source.slice(offset)}</>
}

interface Props {
  language: string
  text: string
  options?: CodeBlockOptions
}

export function CodeBlock({ language, text, options = defaultCodeBlockOptions }: Props) {
  const [highlighted, setHighlighted] = useState<{ language: string; label: string; text: string; tokens: CodeToken[] }>()
  useEffect(() => {
    let current = true
    void import('./codeLanguage').then(async ({ codeLanguage, codeTokens, loadCodeLanguage }) => {
      if (!current) return
      const support = await loadCodeLanguage(language)
      if (current && support) setHighlighted({
        language, label: codeLanguage(language)?.name ?? language, text, tokens: codeTokens(support, text),
      })
    }).catch(() => { /* 本文は言語定義の取得前からプレーンテキストで読める。 */ })
    return () => { current = false }
  }, [language, text])
  const tokens = highlighted?.language === language && highlighted.text === text ? highlighted.tokens : null
  return <div className="sousarc-code" data-language={language}>
    <div className="code-language">{highlighted?.language === language ? highlighted.label : language}</div>
    <pre style={{ tabSize: options.indentWidth }}><code>{tokens ? renderCode(text, tokens) : text}</code></pre>
  </div>
}
