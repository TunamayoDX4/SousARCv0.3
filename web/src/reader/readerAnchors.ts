const disclosure = 'details:is(.reader-section-content, .reader-collapse)'

export function revealReaderAnchor(pane: HTMLElement, anchor: string, bodySearch = false) {
  const destination = pane.querySelector<HTMLElement>(`.reader-content [data-anchor="${CSS.escape(anchor)}"]`)
  if (!destination) return null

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
