import { Schema, type DOMOutputSpec, type Mark, type MarkSpec, type Node as PMNode, type NodeSpec } from 'prosemirror-model'
import { encodeBase64Url } from '../auth/encoding.ts'
import { parseSpans, tableDOMAttrs, tableDOMContent } from './tableDOM.ts'
import { frameSpecs } from './frameSpecs.ts'
import { formatSpecs } from './inlineSpecs.ts'
import { documentLink } from '../reader/documentLink.ts'
import { imageSpec, readImageSettings } from './imageBlock.ts'
import { parseClipboardImage } from './imageSettings.ts'
import { clipboardReference } from './referenceSpec.ts'

export type BlockEndCursor =
  | { enabled: true }
  | { enabled: false, fallback: 'textEnd' | 'lastParagraphEnd' }

declare module 'prosemirror-model' {
  interface NodeSpec {
    // Applies only after this node. ProseMirror checks createGapCursor on both sides.
    blockEndCursor?: BlockEndCursor
  }
}

export function newKey(): string {
  return encodeBase64Url(crypto.getRandomValues(new Uint8Array(8)))
}

export function linkIssue(href: string): string | null {
  if (documentLink(href)) return null
  return 'リンク先には HTTP(S) URL または sarcdoc:文書UUID（必要に応じて #アンカー）を入力してください。'
}

const key = { default: null }
const keyed = { key }
const anchored = { anchor: key }
const section: NodeSpec = {
  attrs: anchored, defining: true, content: 'heading block*', group: 'block', createGapCursor: true,
  blockEndCursor: { enabled: true },
  parseDOM: [{ tag: 'section' }],
  toDOM: node => ['section', { class: 'reader-section', 'data-anchor': node.attrs.anchor }, 0],
}
const heading: NodeSpec = {
  attrs: { level: { default: 2 } }, content: 'text*', marks: '', defining: true, createGapCursor: true,
  blockEndCursor: { enabled: true },
  parseDOM: [1, 2, 3, 4, 5, 6].map(level => ({ tag: 'h' + level, attrs: { level } })),
  toDOM: node => ['h' + node.attrs.level, { class: 'reader-heading' }, 0],
}
const list: NodeSpec = {
  attrs: keyed, group: 'block', content: 'list_item*', createGapCursor: true,
  blockEndCursor: { enabled: false, fallback: 'lastParagraphEnd' },
}
const rowGroup: NodeSpec = { content: 'table_row*' }
const spans = { rowspan: { default: 1 }, colspan: { default: 1 } }
function domSpans(attrs: Record<string, unknown>) {
  return { rowspan: attrs.rowspan === 1 ? null : attrs.rowspan, colspan: attrs.colspan === 1 ? null : attrs.colspan }
}
const cell: NodeSpec = { attrs: { key, ...spans }, content: 'inline*', isolating: true }

const wrapperSelectors = { strong: 'strong,b', em: 'em', i: 'i', small: 'small', s: 's,strike,del', a: 'a' }
const wrapperSelector = [...Object.values(wrapperSelectors), 'ruby', 'span[data-text-color]', 'span[data-background-color]'].join(',')

function wrapper(tag: keyof typeof wrapperSelectors): MarkSpec {
  const isLink = tag === 'a'
  return {
    attrs: { key, depth: { default: null }, ...(isLink ? { href: { default: '' } } : {}) },
    excludes: '', inclusive: !isLink,
    parseDOM: [{ tag: wrapperSelectors[tag], getAttrs: (dom: HTMLElement) => {
      const depth = dom.getAttribute('data-ssdf-depth')
      let nesting = 0
      for (let parent = dom.parentElement; parent; parent = parent.parentElement) {
        if (parent.matches(wrapperSelector)) nesting++
      }
      return {
        key: dom.getAttribute('data-ssdf-key') ?? newKey(),
        depth: depth === null ? nesting : Number(depth),
        ...(isLink ? { href: dom.getAttribute('data-ssdf-href') ?? dom.getAttribute('href') ?? '' } : {}),
      }
    } }],
    toDOM: mark => {
      const attrs = { 'data-ssdf-depth': mark.attrs.depth, 'data-ssdf-key': mark.attrs.key }
      if (!isLink) return [tag, attrs, 0]
      const href: string = mark.attrs.href
      return ['a', { ...attrs, href: linkIssue(href) ? null : href, title: href, 'data-ssdf-href': href }, 0]
    },
  }
}

export const schema = new Schema({
  nodes: {
    doc: { content: 'root_section', attrs: { version: { default: 10 }, metadata: { default: null } } },
    paragraph: {
      group: 'block', attrs: keyed, content: '(inline | inline_function)*', createGapCursor: true,
      blockEndCursor: { enabled: false, fallback: 'textEnd' },
      parseDOM: [{ tag: 'p' }], toDOM: () => ['p', 0],
    },
    root_section: { ...section, group: undefined, content: 'root_heading block*', isolating: true,
      parseDOM: [{ tag: 'section', context: 'doc/' }] },
    root_heading: { ...heading, attrs: {}, parseDOM: [{ tag: 'h1', context: 'root_section/' }],
      toDOM: () => ['h1', { class: 'reader-heading' }, 0] },
    section, heading,
    ...frameSpecs,
    quote: { group: 'block', attrs: keyed, content: 'block*', defining: true, createGapCursor: true,
      blockEndCursor: { enabled: true },
      parseDOM: [{ tag: 'blockquote' }], toDOM: () => ['blockquote', 0] },
    bullet_list: { ...list, parseDOM: [{ tag: 'ul' }], toDOM: () => ['ul', 0] },
    ordered_list: { ...list, parseDOM: [{ tag: 'ol' }], toDOM: () => ['ol', 0] },
    list_item: { attrs: keyed, content: 'block*', defining: true,
      parseDOM: [{ tag: 'li' }], toDOM: () => ['li', 0] },
    table: { attrs: { ...anchored, headerPosition: { default: 'none' }, tableId: key, description: key }, group: 'block', content: 'caption? table_head? table_body', isolating: true,
      blockEndCursor: { enabled: true },
      parseDOM: [{ tag: 'table', getAttrs: tableDOMAttrs, getContent: tableDOMContent }], toDOM: node => [
        'div', { class: 'reader-table', 'data-anchor': node.attrs.anchor, role: 'region',
          'aria-label': node.firstChild?.type.name === 'caption' ? node.firstChild.textContent || '表' : '表' },
        ['table', { 'data-header-position': node.attrs.headerPosition, 'data-table-id': node.attrs.tableId, 'data-table-description': node.attrs.description }, 0],
      ] },
    caption: { content: 'text*', marks: '', parseDOM: [{ tag: 'caption' }], toDOM: () => ['caption', 0] },
    table_head: { ...rowGroup, parseDOM: [{ tag: 'thead' }], toDOM: () => ['thead', 0] },
    table_body: { ...rowGroup, parseDOM: [{ tag: 'tbody' }], toDOM: () => ['tbody', 0] },
    table_row: { attrs: keyed, content: '(table_cell | table_header | function_cell)*', parseDOM: [{ tag: 'tr' }], toDOM: () => ['tr', 0] },
    // The only child is a selection target. The result is rendered outside the editable tree.
    // No parseDOM rule can turn clipboard HTML into an executable expression.
    function_cell: { attrs: { key, ...spans, formula: {} }, content: 'function_value', marks: '', isolating: true,
      toDOM: node => ['td', { ...domSpans(node.attrs), class: 'function-cell' }, 0] },
    function_value: { inline: true, atom: true, selectable: true,
      toDOM: () => ['span', { class: 'function-value', contenteditable: 'false' }] },
    table_cell: { ...cell, parseDOM: [{ tag: 'td', getAttrs: parseSpans }], toDOM: node => ['td', domSpans(node.attrs), 0] },
    table_header: { ...cell, attrs: { key, ...spans, scope: { default: 'row' } },
      parseDOM: [{ tag: 'th', getAttrs: dom => ({ ...parseSpans(dom), scope: dom.closest('thead') ? 'col' : 'row' }) }],
      toDOM: node => ['th', { ...domSpans(node.attrs), scope: node.attrs.scope }, 0] },
    code_block: { attrs: { key, language: { default: 'markdown' } }, group: 'block', content: 'text*',
      marks: '', code: true, defining: true, createGapCursor: true,
      blockEndCursor: { enabled: true },
      parseDOM: [{ tag: 'pre', preserveWhitespace: 'full', getAttrs: dom => ({ language: dom.dataset.language ?? 'markdown' }) }],
      toDOM: node => ['pre', { 'data-language': node.attrs.language }, ['code', 0]] },
    // A clipboard fragment has neither a parse rule nor a source identifier.
    inline_function: {
      attrs: { key, name: key, outputs: {} }, inline: true, atom: true, selectable: true,
      toDOM: () => ['span', { contenteditable: 'false' }, '［関数］'], leafText: () => '［関数］',
    },
    block_function: {
      attrs: { key, name: key, outputs: {} }, group: 'block', atom: true, selectable: true,
      blockEndCursor: { enabled: true }, createGapCursor: true,
      toDOM: () => ['div', { contenteditable: 'false' }, '［関数］'], leafText: () => '［関数］',
    },
    block_reference: { group: 'block', attrs: { key, ref: {} }, atom: true, selectable: true,
      blockEndCursor: { enabled: true }, createGapCursor: true,
      toDOM: () => ['div', { contenteditable: 'false' }, '［参照］'], leafText: () => '［参照］' },
    horizontal_rule: { attrs: keyed, group: 'block', selectable: true, leafText: () => '---',
      blockEndCursor: { enabled: true },
      parseDOM: [{ tag: 'hr' }], toDOM: () => ['hr'] },
    image: imageSpec,
    inline_reference: {
      attrs: { key, ref: {} }, inline: true, group: 'inline', atom: true, selectable: true,
      parseDOM: [{ tag: 'span[data-ssdf-reference]', getAttrs: dom => clipboardReference(dom.dataset.ssdfReference) }],
      toDOM: node => ['span', { 'data-ssdf-reference': JSON.stringify(node.attrs.ref), contenteditable: 'false' }, '［参照］'],
      leafText: () => '［参照］',
    },
    inline_image: {
      attrs: imageSpec.attrs, leafText: imageSpec.leafText,
      inline: true, group: 'inline', atom: true, selectable: true,
      parseDOM: [{ tag: 'span[data-ssdf-image]', getAttrs: dom => parseClipboardImage(dom.dataset.ssdfImage) ?? false }],
      toDOM: node => ['span', { 'data-ssdf-image': JSON.stringify(readImageSettings(node.attrs)) }],
    },
    text: { group: 'inline' },
    hard_break: {
      inline: true, group: 'inline', selectable: false, linebreakReplacement: true,
      leafText: () => '\n', parseDOM: [{ tag: 'br' }], toDOM: () => ['br'],
    },
    // PM has no empty text node. A marked atom carries an empty leaf or the path to a childless wrapper.
    empty_inline: { inline: true, group: 'inline', atom: true,
      attrs: { leaf: { default: true } },
      parseDOM: [{ tag: 'span[data-ssdf-empty]', getAttrs: dom => ({ leaf: dom.dataset.ssdfEmpty === 'leaf' }) }],
      toDOM: node => ['span', { 'data-ssdf-empty': node.attrs.leaf ? 'leaf' : 'wrapper', 'aria-hidden': 'true' }] },
  },
  marks: {
    ...formatSpecs,
    strong: wrapper('strong'), emphasis: wrapper('em'), link: wrapper('a'),
    italic: wrapper('i'), small: wrapper('small'), strike: wrapper('s'),
    code: { code: true, parseDOM: [{ tag: 'code' }], toDOM: () => ['code', 0] },
    // Adjacent PM text merges only when its complete mark set matches.
    text_key: { attrs: keyed,
      parseDOM: [{ tag: 'span[data-ssdf-text]', getAttrs: dom => ({ key: dom.dataset.ssdfText }) }],
      toDOM: (mark): DOMOutputSpec => ['span', { 'data-ssdf-text': mark.attrs.key }, 0] },
  },
})

/** SSDF leaves that interrupt every text wrapper, including ruby and links. */
export function unmarkedInline(node: PMNode) {
  return node.type === schema.nodes.inline_image || node.type === schema.nodes.inline_reference || node.type === schema.nodes.inline_function
}

export function wrappers(marks: readonly Mark[]) {
  return marks.filter(mark => 'depth' in mark.attrs)
    .sort((a, b) => (a.attrs.depth ?? Infinity) - (b.attrs.depth ?? Infinity))
}
