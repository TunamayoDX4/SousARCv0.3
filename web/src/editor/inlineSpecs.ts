import type { Mark, MarkSpec } from 'prosemirror-model'
import { encodeBase64Url } from '../auth/encoding.ts'
import { validLabel, type ColorName } from './formatTypes.ts'

const formatAttrs = { key: { default: null }, depth: { default: null } }
export const hexColor = /^#[0-9a-f]{6}$/

function domAttrs(mark: Mark) {
  return { 'data-ssdf-key': mark.attrs.key, 'data-ssdf-depth': mark.attrs.depth }
}

function parseAttrs(dom: HTMLElement) {
  // Marks in our own HTML carry the SSDF order. Foreign HTML can use PM's mark order.
  const depth = dom.getAttribute('data-ssdf-depth')
  const key = dom.getAttribute('data-ssdf-key') ?? encodeBase64Url(crypto.getRandomValues(new Uint8Array(8)))
  return { key, depth: depth === null ? null : Number(depth) }
}

function parseColor(value: string) {
  if (hexColor.test(value)) return value
  // CSSOM serializes a six-digit hex color on foreign HTML as rgb().
  const rgb = /^rgb\((\d{1,3}),\s*(\d{1,3}),\s*(\d{1,3})\)$/.exec(value)
  if (!rgb) return null
  const channels = rgb.slice(1).map(Number)
  return channels.every(channel => channel <= 255)
    ? '#' + channels.map(channel => channel.toString(16).padStart(2, '0')).join('') : null
}

function colorSpec(name: ColorName, property: 'color' | 'background-color'): MarkSpec {
  const attr = `data-${name.replace('_', '-')}`
  return {
    attrs: { ...formatAttrs, color: {} },
    parseDOM: [{ tag: `span[${attr}],span[style]`, getAttrs(dom) {
      const color = parseColor(dom.getAttribute(attr) ?? dom.style.getPropertyValue(property))
      return color ? { ...parseAttrs(dom), color } : false
    }, consuming: false }],
    toDOM: mark => ['span', { ...domAttrs(mark), [attr]: mark.attrs.color, style: `${property}: ${mark.attrs.color}` }, 0],
  }
}

export const formatSpecs = {
  ruby: {
    attrs: { ...formatAttrs, reading: {} }, inclusive: false,
    parseDOM: [{ tag: 'rt,rp', ignore: true }, { tag: 'ruby', getAttrs(dom) {
      const readings = Array.from(dom.children).filter(child => child.localName === 'rt')
      const reading = readings.length === 1 ? readings[0].textContent : null
      if (!reading || !validLabel(reading) || dom.parentElement?.closest('ruby')) return false
      return { ...parseAttrs(dom), reading }
    } }],
    // Ruby has the first mark rank, so a change of any other mark in the base
    // still produces a single <rt> in the editor and in HTML copies.
    toDOM: mark => ['ruby', domAttrs(mark), ['span', { 'data-ruby-base': '' }, 0],
      ['rt', { contenteditable: 'false' }, mark.attrs.reading]],
  } satisfies MarkSpec,
  text_color: colorSpec('text_color', 'color'),
  background_color: colorSpec('background_color', 'background-color'),
}
