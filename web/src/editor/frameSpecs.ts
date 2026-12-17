import type { DOMOutputSpec, Node as PMNode, NodeSpec } from 'prosemirror-model'
import { boxLabels, type BoxKind } from '../reader/types.ts'
import { validLabel, type FrameOptions } from './formatTypes.ts'

export function frameTitle(node: PMNode): string {
  return node.attrs.title ?? (node.type.name === 'collapse' ? '詳細' :
    node.attrs.kind === 'plain' ? '' : boxLabels[node.attrs.kind as BoxKind])
}

export function frameDOMAttributes(node: PMNode) {
  const type = node.type.name
  return {
    class: 'reader-frame reader-' + type,
    'data-frame': type,
    'data-ssdf-key': node.attrs.key,
    'data-title': node.attrs.title,
    'data-kind': type === 'box' ? node.attrs.kind : null,
    'data-default-close': type === 'collapse' ? String(node.attrs.default_close) : null,
  }
}

function frameSpec(type: FrameOptions['type']): NodeSpec {
  return {
    group: 'block', content: 'block*', defining: true, isolating: true, createGapCursor: true,
    blockEndCursor: { enabled: true },
    attrs: {
      key: { default: null }, title: { default: null },
      ...(type === 'collapse' ? { default_close: { default: true } } : { kind: { default: 'plain' } }),
    },
    toDOM(node) {
      const body: DOMOutputSpec = ['div', { class: 'reader-frame-body' }, 0]
      const title = frameTitle(node)
      const attrs = frameDOMAttributes(node)
      return title ? ['div', attrs, ['div', { class: 'reader-frame-title' }, title], body] : ['div', attrs, body]
    },
    parseDOM: [{
      tag: `div[data-frame="${type}"]`,
      contentElement: ':scope > .reader-frame-body',
      getAttrs(dom) {
        if (!dom.querySelector(':scope > .reader-frame-body')) return false
        const title = dom.dataset.title
        const kind = dom.dataset.kind
        return {
          key: dom.dataset.ssdfKey ?? null,
          title: title && validLabel(title) ? title : null,
          ...(type === 'collapse' ? { default_close: dom.dataset.defaultClose !== 'false' } :
            { kind: kind && Object.hasOwn(boxLabels, kind) ? kind : 'plain' }),
        }
      },
    }],
  }
}

export const frameSpecs = { collapse: frameSpec('collapse'), box: frameSpec('box') }
