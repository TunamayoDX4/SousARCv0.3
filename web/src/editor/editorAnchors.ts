import { readAnchor } from '../reader/documentLink.ts'

export function editorHeadingAnchor(root: HTMLElement, element: Element): string | null {
  const heading = element.closest(':is(h1, h2, h3, h4, h5, h6).reader-heading')
  const section = heading?.parentElement
  if (!section?.matches('section.reader-section[data-anchor]') || !root.contains(section)) return null
  return readAnchor('#' + section.getAttribute('data-anchor'))
}

export function scrollEditorAnchor(surface: HTMLElement, anchor: string): 'hidden' | 'missing' | 'scrolled' {
  if (!surface.isConnected || !surface.getClientRects().length) return 'hidden'
  const value = readAnchor('#' + anchor)
  const target = value && surface.querySelector(`:is(section.reader-section, .reader-table, .editor-reference > .reference-view)[data-anchor="${value}"]`)
  if (!target) return 'missing'
  if (target.getClientRects?.().length === 0) return 'hidden'
  target.scrollIntoView({ block: 'start', inline: 'nearest' })
  return 'scrolled'
}
