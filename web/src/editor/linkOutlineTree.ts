import type { BlockNode, DocumentBody, HeadingLevel } from '../reader/types.ts'

interface OutlineHeading {
  anchor: string
  level: HeadingLevel
  title: string
  children: OutlineHeading[]
}

function collectHeading(node: BlockNode<boolean>, headings: OutlineHeading[]) {
  switch (node.type) {
    case 'section': {
      const children: OutlineHeading[] = []
      for (const child of node.children) collectHeading(child, children)
      headings.push({ anchor: node.anchor, ...node.heading, children })
      break
    }
    case 'quote':
    case 'collapse':
    case 'box':
      for (const child of node.children) collectHeading(child, headings)
      break
    case 'list':
      for (const item of node.children) {
        for (const child of item.children) collectHeading(child, headings)
      }
      break
  }
}

export function linkOutlineHeadings(body: DocumentBody<boolean> | null) {
  const headings: OutlineHeading[] = []
  if (body) collectHeading(body['doc-root'], headings)
  return headings
}

function normalize(text: string) {
  return text.normalize('NFKC').trim().toLowerCase()
}

function matchingHeadings(headings: readonly OutlineHeading[], query: string): OutlineHeading[] {
  return headings.flatMap(heading => {
    const children = matchingHeadings(heading.children, query)
    return children.length || normalize(heading.title).includes(query) ? [{ ...heading, children }] : []
  })
}

interface OutlineRow {
  anchor: string
  level: HeadingLevel
  title: string
  depth: number
  position: number
  size: number
  parent: string | null
  expanded?: boolean
  matched: boolean
}

export function linkOutlineRows(headings: readonly OutlineHeading[], input: string, collapsed: ReadonlySet<string>) {
  const query = normalize(input)
  const rows: OutlineRow[] = []
  function append(siblings: readonly OutlineHeading[], depth: number, parent: string | null) {
    siblings.forEach(({ anchor, title, level, children }, index) => {
      const expanded = children.length ? !collapsed.has(anchor) : undefined
      rows.push({
        anchor, title, level, depth, parent, expanded, position: index + 1, size: siblings.length,
        matched: !!query && normalize(title).includes(query),
      })
      if (expanded) append(children, depth + 1, anchor)
    })
  }
  append(query ? matchingHeadings(headings, query) : headings, 1, null)
  return rows
}
