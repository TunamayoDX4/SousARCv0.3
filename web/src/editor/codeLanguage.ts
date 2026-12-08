import { LanguageDescription, type LanguageSupport } from '@codemirror/language'
import { languages } from '@codemirror/language-data'
import { classHighlighter, highlightTree } from '@lezer/highlight'

export { classHighlighter as codeHighlighter }
export const languageChoices = [...languages].sort((a, b) => a.name.localeCompare(b.name, 'en'))

export function codeLanguage(label: string) {
  return LanguageDescription.matchLanguageName(languages, label, false) ??
    languages.find(language => language.extensions.includes(label.toLowerCase())) ?? null
}

export function loadCodeLanguage(label: string): Promise<LanguageSupport | null> {
  return codeLanguage(label)?.load() ?? Promise.resolve(null)
}

export interface CodeToken { from: number; to: number; classes: string }

export function codeTokens(language: LanguageSupport, source: string): CodeToken[] {
  const tokens: CodeToken[] = []
  highlightTree(language.language.parser.parse(source), classHighlighter, (from, to, classes) => {
    tokens.push({ from, to, classes })
  })
  return tokens
}
