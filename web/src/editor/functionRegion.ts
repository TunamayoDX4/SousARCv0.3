import type { Node as PMNode } from 'prosemirror-model'
import { readAnchor } from '../reader/documentLink.ts'
import type { BlockFunction, FunctionOutput, InlineFunction, OutputKind } from '../reader/types.ts'

export type BodyFunction = InlineFunction | BlockFunction
export const outputLabels: Record<OutputKind, string> = {
  number: '数値', text: '文字列', inline: 'インライン', blocks: 'ブロック列',
}

export function isRegion(node: PMNode) {
  return node.type.name === 'inline_function' || node.type.name === 'block_function'
}

export function readRegion(node: PMNode): BodyFunction {
  const { key, name, outputs } = node.attrs
  return { type: node.isInline ? 'inline_function' : 'block_function', key, ...(name != null && { name }), outputs }
}

export function ownsOutput(node: PMNode, key: string) {
  return isRegion(node) && readRegion(node).outputs.some(output => output.key === key)
}

function validName(name: string) {
  return typeof name === 'string' && /\P{White_Space}/u.test(name) &&
    !/[\p{Cc}\p{Cs}\u2028\u2029]/u.test(name) && [...name].length <= 128
}

export function regionIssue(region: BodyFunction) {
  const { name, outputs } = region
  if (!readAnchor('#' + region.key)) return '領域キーを確認してください。'
  if (name !== undefined && !validName(name)) return '領域名は空白以外を含む1行、128文字以内で入力してください。'
  if (!Array.isArray(outputs) || !outputs.length || outputs.length > 32) return '出力は1〜32件にしてください。'
  if (region.type === 'inline_function' && (outputs.length !== 1 || outputs[0].kind === 'blocks')) {
    return '複数の出力や箇条書きにはブロック関数を選んでください。'
  }
  const names = new Set<string>()
  const keys = new Set([region.key])
  for (const output of outputs) {
    if (!readAnchor('#' + output.key) || keys.has(output.key)) return '出力キーを確認してください。'
    keys.add(output.key)
    if (output.name === undefined) {
      if (outputs.length > 1) return '複数の出力にはそれぞれ出力名が必要です。'
    } else {
      if (!validName(output.name)) return '出力名は空白以外を含む1行、128文字以内で入力してください。'
      const normalized = output.name.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '').normalize('NFC')
      if (names.has(normalized)) return '同じ領域の出力名が重複しています。'
      names.add(normalized)
    }
    if (!Object.hasOwn(outputLabels, output.kind) || ![1, 2, 3, 4].includes(output.formula?.language_version) ||
        typeof output.formula.source !== 'string' || !output.formula.source.trim() ||
        Object.keys(output).some(field => !['name', 'key', 'kind', 'formula'].includes(field)) ||
        Object.keys(output.formula).some(field => !['language_version', 'source'].includes(field))) return '出力の式を確認してください。'
  }
  return undefined
}

export function resultExpression(region: BodyFunction, output: FunctionOutput) {
  return `result("${region.key}", "${output.key}", "${output.kind}")`
}

// Only used for labels and deletion warnings. Evaluation and syntax checks stay in the worker.
export function* resultReferences(source: string) {
  const references = /"(?:[^"\\]|\\.)*"|\bresult\s*\(\s*"([\w-]+)"\s*,\s*"([\w-]+)"\s*,\s*"(number|text|inline|blocks)"\s*\)/gu
  for (const [, region, output, kind] of source.matchAll(references)) {
    if (region) yield { region, output, kind }
  }
}

export function referencedNames(source: string, regions: BodyFunction[]) {
  const labels = new Map<string, string>()
  for (const ref of resultReferences(source)) {
    const region = regions.find(item => item.key === ref.region)
    const output = region?.outputs.find(item => item.key === ref.output && item.kind === ref.kind)
    if (region && output) labels.set(output.key, (region.name ?? region.key) + ' › ' + (output.name ?? '結果'))
  }
  return [...labels.values()]
}
