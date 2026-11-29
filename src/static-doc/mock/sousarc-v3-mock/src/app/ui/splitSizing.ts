export type SplitDirection = 'columns' | 'rows'

export type SplitSize =
  | { type: 'fixed'; basis: string | number }
  | { type: 'flex'; weight: number }

export interface AdjacentPaneSizes {
  before: SplitSize
  after: SplitSize
  beforePixels: number
  afterPixels: number
  beforeMinimum: number
  afterMinimum: number
}

/** Resize only the adjacent pair, retaining fixed sizes or the total flex weight. */
export function resizeAdjacentPanes(
  sizes: AdjacentPaneSizes,
  delta: number,
): [SplitSize, SplitSize] {
  const { before, after, beforePixels, afterPixels, beforeMinimum, afterMinimum } = sizes
  const movement = Math.max(beforeMinimum - beforePixels,
    Math.min(delta, afterPixels - afterMinimum))
  const nextBefore = beforePixels + movement
  const nextAfter = afterPixels - movement

  if (before.type === 'flex' && after.type === 'flex') {
    const weight = before.weight + after.weight
    const total = beforePixels + afterPixels
    return [
      { type: 'flex', weight: weight * nextBefore / total },
      { type: 'flex', weight: weight * nextAfter / total },
    ]
  }

  return [
    before.type === 'fixed' ? { type: 'fixed', basis: nextBefore } : before,
    after.type === 'fixed' ? { type: 'fixed', basis: nextAfter } : after,
  ]
}
