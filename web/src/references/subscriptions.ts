import type { BlockNode, EditableBody } from '../reader/types.ts'
import type { Calculation } from './reference.worker.ts'
import type { AnyReferenceNode } from './types.ts'

// This is a property of the authored request. Neither an empty dependency
// list nor a result reading the draft rules out an external lookup.
export function localIndex(node: AnyReferenceNode, documentKey: string) {
  return node.ref.kind === 'index' && (node.ref.document === undefined || node.ref.document === documentKey)
}

// Only detect placement changes. The resolver applies the nesting limit.
export function blockDepths(body: EditableBody) {
  const depths = new Map<string, number>()
  function visit(block: BlockNode<true>, depth: number) {
    if (block.type === 'block_reference') {
      if (block.ref.kind !== 'index') depths.set(block.key, depth)
    } else if (block.type === 'list') {
      // The list and its item are separate ancestors.
      for (const item of block.children) for (const child of item.children) visit(child, depth + 2)
    } else if (block.type !== 'paragraph' && 'children' in block) {
      for (const child of block.children) visit(child, depth + 1)
    }
  }
  visit(body['doc-root'], 0)
  return depths
}

// A trial has a single override. Display subscriptions can share a session
// unless two previews use the same insertion key with different selections.
export function nextBatch<T extends { node: AnyReferenceNode } | { calculation: Calculation }>(queued: ReadonlySet<T>): {
  batch: T[]; refs: AnyReferenceNode[]; calculation?: Calculation
} {
  const [first] = queued
  if (first && 'calculation' in first) return { batch: [first], refs: [], calculation: first.calculation }

  const batch: T[] = []
  const refs = new Map<string, AnyReferenceNode>()
  for (const item of queued) {
    if (!('node' in item)) continue
    const other = refs.get(item.node.key)
    if (other && JSON.stringify(other) !== JSON.stringify(item.node)) continue
    refs.set(item.node.key, item.node)
    batch.push(item)
  }
  return { batch, refs: [...refs.values()], calculation: undefined }
}
