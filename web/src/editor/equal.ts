// MessagePack と JS でプロパティの順番が異なっても、同じ本文や参照指定は変更として扱わない。
export function equal(left: unknown, right: unknown): boolean {
  if (left === right) return true
  if (!left || !right || typeof left !== 'object' || typeof right !== 'object') return false
  if (Array.isArray(left) || Array.isArray(right)) {
    return Array.isArray(left) && Array.isArray(right) && left.length === right.length
      && left.every((value, index) => equal(value, right[index]))
  }
  const other = right as Record<string, unknown>
  const keys = Object.keys(left)
  return keys.length === Object.keys(other).length
    && Object.entries(left).every(([key, value]) => Object.hasOwn(other, key) && equal(value, other[key]))
}
