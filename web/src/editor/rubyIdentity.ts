import type { Mark, Node as PMNode } from 'prosemirror-model'
import type { Transaction } from 'prosemirror-state'
import type { Mapping } from 'prosemirror-transform'
import { schema, wrappers } from './schema.ts'

const lineBoundary = /[\r\n\v\f\u0085\u2028\u2029]/u

export function rubyLineBoundary(node: PMNode) {
  return node.type === schema.nodes.inline_image || node.type === schema.nodes.hard_break || (node.isText && lineBoundary.test(node.text!))
}

type Piece = { node: PMNode; from: number; to: number }
type Run = { mark: Mark; pieces: Piece[]; hasText: boolean }

function rubyRuns(doc: PMNode): Run[] {
  const type = schema.marks.ruby
  if (!type) return []
  const runs: Run[] = []
  doc.descendants((parent, at) => {
    if (!parent.isTextblock) return
    let run: Run | undefined
    parent.forEach((node, offset) => {
      const mark = type.isInSet(node.marks)
      if (!mark) {
        run = undefined
        return
      }
      const from = at + 1 + offset
      const piece = { node, from, to: from + node.nodeSize }
      const boundary = rubyLineBoundary(node)
      if (!run || !mark.eq(run.mark) || boundary) {
        run = { mark, pieces: [], hasText: false }
        runs.push(run)
      }
      run.pieces.push(piece)
      run.hasText ||= node.isText && !boundary
      if (boundary) run = undefined
    })
    return false
  })
  return runs
}

// Color/style edits can turn one of ruby's ancestors into several ranges. Move
// the single ruby above just those ancestors that no longer cover the full base.
function keepRubyTogether(tr: Transaction, { mark, pieces }: Run) {
  if (pieces.length < 2) return
  const paths = pieces.map(({ node }) => wrappers(node.marks))
  const indices = paths.map(path => path.findIndex(item => item.eq(mark)))
  let shared = indices.reduce((min, index) => Math.min(min, index))
  for (const path of paths) {
    for (let i = 0; i < shared; i++) {
      if (!path[i].eq(paths[0][i])) shared = i
    }
  }
  if (indices.every(index => index === shared)) return
  for (const [i, path] of paths.entries()) {
    const { from, to } = pieces[i]
    path.splice(indices[i], 1)
    path.splice(shared, 0, mark)
    for (const [depth, wrapper] of path.entries()) {
      if (wrapper.attrs.depth === depth) continue
      tr.removeMark(from, to, wrapper)
      tr.addMark(from, to, wrapper.type.create({ ...wrapper.attrs, depth }))
    }
  }
}

export function repairRuby(tr: Transaction, before: PMNode, mapping: Mapping) {
  const runs = rubyRuns(tr.doc)
  const owners = new Map<string, Run>()
  const duplicates = new Set<string>()
  for (const run of runs) {
    const key: string | null = run.mark.attrs.key
    if (!run.hasText || !key) continue
    if (owners.has(key)) duplicates.add(key)
    else owners.set(key, run)
  }
  if (duplicates.size) {
    const origins = new Map<string, number>()
    for (const run of rubyRuns(before)) {
      const key: string = run.mark.attrs.key
      if (duplicates.has(key)) origins.set(key, mapping.map(run.pieces[0].from, 1))
    }
    for (const run of runs) {
      const key: string = run.mark.attrs.key
      const origin = origins.get(key)
      if (run.hasText && origin !== undefined && run.pieces[0].from <= origin && origin < run.pieces.at(-1)!.to) {
        owners.set(key, run)
      }
    }
  }
  for (const run of runs) {
    const key = run.mark.attrs.key
    if (!run.hasText || (key && owners.get(key) !== run)) {
      tr.removeMark(run.pieces[0].from, run.pieces.at(-1)!.to, run.mark)
    } else keepRubyTogether(tr, run)
  }
}
