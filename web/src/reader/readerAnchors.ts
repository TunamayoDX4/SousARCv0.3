import type { AnchorRequest } from './tabs.ts'

const disclosure = 'details:is(.reader-section-content, .reader-collapse)'

export function revealReaderAnchor(pane: HTMLElement, anchor: string, bodySearch = false, target?: AnchorRequest['target']) {
  const key = CSS.escape(anchor)
  const destination = target === 'insertion'
    ? pane.querySelector<HTMLElement>(`.reader-content .reference-view[data-anchor="${key}"]`)
    : pane.querySelector<HTMLElement>(`.reader-content :is(.reader-section, .reader-table)[data-anchor="${key}"]`)
      ?? (target === 'source' ? pane.querySelector<HTMLElement>(`.reader-content :is(p, td, th, .reader-function)[data-source-key="${key}"]`) : null)
  if (!destination) return null

  return revealDestination(pane, destination, bodySearch)
}

export function revealReaderInspection(pane: HTMLElement, anchor: string, inspection: NonNullable<AnchorRequest['inspection']>) {
  const key = CSS.escape(inspection.key)
  const selector = inspection.kind === 'formula' ? ':is(td, .reader-function-output)' : '.reference-view'
  const destination = inspection.kind === 'link'
    ? pane.querySelector<HTMLElement>(`.reader-content a[data-link-key="${key}"]`)
    : pane.querySelector<HTMLElement>(`.reader-content ${selector}[data-anchor="${key}"]`)
  if (!destination || destination.closest('.reader-section[data-anchor]')?.getAttribute('data-anchor') !== anchor
    || (inspection.kind !== 'formula' && inspection.kind !== 'link' && destination.dataset.reference !== inspection.kind)) return null

  return revealDestination(pane, destination, false)
}

function revealDestination(pane: HTMLElement, destination: HTMLElement, bodySearch: boolean) {
  for (let parent = destination.parentElement; parent && parent !== pane; parent = parent.parentElement) {
    if (parent.matches(disclosure)) (parent as HTMLDetailsElement).open = true
  }
  if (bodySearch && destination.matches('.reader-section')) {
    // A body search hit identifies the enclosing section, even when the match is in a frame.
    for (const details of destination.querySelectorAll<HTMLDetailsElement>(disclosure)) {
      if (details.closest('.reader-section') === destination) details.open = true
    }
  }
  return destination
}
