import type { Node, NodeSpec } from 'prosemirror-model'
import type { EditorView, NodeView, NodeViewConstructor } from 'prosemirror-view'
import { imageBounds, imageDeletedEvent, imageUrl, trackDeletedImages, type ImageSettings } from '../images/types.ts'
import { parseClipboardImage } from './imageSettings.ts'

export { trackDeletedImages } from '../images/types.ts'

export function readImageSettings(attrs: Record<string, unknown>): ImageSettings {
  const { image_key, viewer_enabled, alt, element_description, thumbnail } = attrs as unknown as ImageSettings
  return { image_key, viewer_enabled, alt, element_description, ...(thumbnail && { thumbnail }) }
}

export const imageSpec: NodeSpec = {
  attrs: { key: { default: null }, image_key: {}, viewer_enabled: { default: true },
    alt: { default: '' }, element_description: { default: '' }, thumbnail: { default: null } },
  group: 'block', selectable: true, blockEndCursor: { enabled: true },
  leafText: node => [node.attrs.alt, node.attrs.element_description].filter(Boolean).join('\n'),
  parseDOM: [{ tag: 'figure[data-ssdf-image]', getAttrs: dom => parseClipboardImage(dom.dataset.ssdfImage) ?? false }],
  toDOM: node => {
    const settings = readImageSettings(node.attrs)
    // Rich paste can restore the reference without putting a private URL on the clipboard.
    return ['figure', { 'data-ssdf-image': JSON.stringify(settings) },
      ['p', settings.alt], ['figcaption', settings.element_description]]
  },
}

function imageView(node: Node, view: EditorView, inline: boolean): NodeView {
  const owner = view.dom.ownerDocument
  const window = owner.defaultView
  const dom = owner.createElement(inline ? 'span' : 'figure')
  dom.className = inline ? 'editor-inline-image' : 'editor-image'
  const img = dom.appendChild(owner.createElement('img'))
  img.draggable = false
  img.loading = 'lazy'
  const fallback = dom.appendChild(owner.createElement(inline ? 'span' : 'div'))
  fallback.className = 'editor-image-fallback'
  fallback.hidden = true
  const caption = inline ? null : dom.appendChild(owner.createElement('figcaption'))
  const key = node.attrs.image_key

  function unavailable() {
    img.hidden = true
    fallback.hidden = false
  }
  function deleted(event: Event) {
    if ((event as CustomEvent<string>).detail === key) unavailable()
  }
  function render(settings: ImageSettings) {
    img.alt = settings.alt
    Object.assign(img.style, imageBounds(settings.thumbnail, inline ? 'var(--inline-image-width, 100%)' : '100%'))
    fallback.textContent = settings.alt || '画像を表示できません。'
    if (caption) {
      caption.textContent = settings.element_description
      caption.hidden = !settings.element_description
    }
  }

  render(readImageSettings(node.attrs))
  img.addEventListener('error', unavailable)
  const knownDeleted = window && trackDeletedImages(window).has(key)
  window?.addEventListener(imageDeletedEvent, deleted)
  if (knownDeleted) unavailable()
  else img.src = imageUrl(key)
  return {
    dom,
    update(next) {
      if (next.type !== node.type || next.attrs.image_key !== key) return false
      render(readImageSettings(next.attrs))
      return true
    },
    ignoreMutation: mutation => mutation.type !== 'selection',
    destroy() {
      img.removeEventListener('error', unavailable)
      window?.removeEventListener(imageDeletedEvent, deleted)
    },
  }
}

export const imageBlockView: NodeViewConstructor = (node, view) => imageView(node, view, false)
export const inlineImageView: NodeViewConstructor = (node, view) => imageView(node, view, true)
