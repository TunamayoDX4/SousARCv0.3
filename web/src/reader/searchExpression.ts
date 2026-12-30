export class SearchInputError extends Error {}

import type { SearchCondition } from './searchTypes.ts'

// Quoted words keep spaces and operator names literal. AND binds more tightly than OR.
export function parseSearchExpression(input: string): SearchCondition {
  const tokens = input.match(/"(?:\\.|[^"\\])*"|[()]|[^\s()"]+|"/gu) ?? []
  let index = 0
  function operand(depth: number): SearchCondition {
    if (depth > 32) throw new SearchInputError('条件式の入れ子が深すぎます。')
    const word = tokens[index++]
    if (word === 'NOT') return { not: operand(depth + 1) }
    if (word === '(') {
      const group = disjunction(depth + 1)
      if (tokens[index++] !== ')') throw new SearchInputError('閉じ括弧が必要です。')
      return group
    }
    if (!word || ['AND', 'OR', ')'].includes(word)) throw new SearchInputError('演算子の前後に検索語を入力してください。')
    if (word === '"') throw new SearchInputError('引用符を閉じてください。')
    const term = word.startsWith('"') ? word.slice(1, -1).replace(/\\(["\\])/g, '$1') : word
    if (!term.trim()) throw new SearchInputError('空の語は条件式に使えません。')
    return { term }
  }
  function conjunction(depth: number): SearchCondition {
    const terms = [operand(depth)]
    while (index < tokens.length && !['OR', ')'].includes(tokens[index])) {
      if (tokens[index] === 'AND') index++
      terms.push(operand(depth))
    }
    return terms.length === 1 ? terms[0] : { and: terms }
  }
  function disjunction(depth: number): SearchCondition {
    const groups = [conjunction(depth)]
    while (tokens[index] === 'OR') {
      index++
      groups.push(conjunction(depth))
    }
    return groups.length === 1 ? groups[0] : { or: groups }
  }
  const condition = disjunction(0)
  if (index !== tokens.length) throw new SearchInputError('開き括弧が必要です。')
  return condition
}
