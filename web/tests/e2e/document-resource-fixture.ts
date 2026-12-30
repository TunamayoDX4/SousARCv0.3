import { expect, type Page } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import { crc32, deflateSync } from 'node:zlib'
import type { AccountImage } from '../../src/images/types.ts'
import type { EditableBody, SaveReceipt, TableNode, TextInlineNode } from '../../src/reader/types.ts'
import { book, createPath, editPath, wire } from './editor-library.ts'

const key = (n: number) => Buffer.from([0, 0, 0, 0, 0, 0, 0, n]).toString('base64url')
export { key as imageNodeKey }
const headers = (base: string) => ({ Origin: new URL(base).origin, 'X-SousARC-CSRF': '1' })

// A translucent 2 × 2048 portrait, or a tiny opaque PNG with a private
// ancillary chunk to control the original size independently of compression.
function png(paddedSize?: number) {
  function chunk(type: string, data: Buffer) {
    const bytes = Buffer.alloc(data.length + 12)
    bytes.writeUInt32BE(data.length)
    bytes.write(type, 4)
    data.copy(bytes, 8)
    bytes.writeUInt32BE(crc32(bytes.subarray(4, -4)), bytes.length - 4)
    return bytes
  }
  const signature = Buffer.from('89504e470d0a1a0a', 'hex')
  const height = paddedSize ? 1 : 2048
  const header = Buffer.from('00000002000000000806000000', 'hex')
  header.writeUInt32BE(height, 4)
  const pixels = Buffer.alloc(height * 9, paddedSize ? 255 : 128)
  for (let i = 0; i < pixels.length; i += 9) pixels[i] = 0
  const parts = [signature, chunk('IHDR', header), chunk('IDAT', deflateSync(pixels)), chunk('IEND', Buffer.alloc(0))]
  if (paddedSize) {
    const size = parts.reduce((n, part) => n + part.length, 0)
    parts.splice(2, 0, chunk('saRc', Buffer.alloc(paddedSize - size - 12)))
  }
  return Buffer.concat(parts)
}

function documentBody(image_key: string): EditableBody {
  const image = (key: string, alt: string) => ({
    key, image_key, alt, element_description: alt + 'の説明', viewer_enabled: true,
  })
  const styled: TextInlineNode<true> = { type: 'text_color', key: key(8), color: '#3366cc', children: [
    { type: 'background_color', key: key(9), color: '#fff0aa', children: [
      { type: 'link', key: key(10), href: 'https://example.invalid/', children: [
        { type: 'ruby', key: key(12), reading: 'つきかげ', children: [
          { type: 'text', key: key(11), text: '月影' },
        ] },
      ] },
      { type: 'code', key: key(13), text: 'x<&y' },
    ] },
  ] }
  const table: TableNode<true> = {
    type: 'table',
    header: { metadata: { key: key(5) }, settings: { header_position: 'first_row' } },
    body: { rows: [
      { type: 'table_row', key: key(6), cols: [
        { type: 'table_cell', key: key(7), colspan: 2, children: [styled] },
        { type: 'dummy', count: 1 },
      ] },
      { type: 'table_row', key: key(14), cols: [
        { type: 'table_cell', key: key(15), children: [
          { type: 'text', key: key(17), text: '月影' },
          { type: 'inline_image', ...image(key(16), 'セル図') },
        ] },
        { type: 'table_cell', key: key(18), children: [] },
      ] },
    ] },
  }
  return {
    schema_version: 10,
    'doc-root': {
      type: 'section', anchor: key(0), heading: { level: 1, title: '図録' }, children: [
        { type: 'image', ...image(key(1), '表紙') },
        { type: 'section', anchor: key(2), heading: { level: 2, title: '観察記録' }, children: [
          { type: 'collapse', key: key(3), title: '夜空', default_close: false, children: [
            table,
            { type: 'collapse', key: key(4), default_close: true, children: [
              { type: 'paragraph', key: key(19), children: [{ type: 'text', key: key(20), text: '内側の観測値' }] },
              { type: 'image', ...image(key(21), '拡大図') },
            ] },
          ] },
        ] },
      ],
    },
  }
}

export async function saveImageDocument(page: Page, base: string, body: EditableBody, previous?: SaveReceipt) {
  const bindings = await wire()
  const command = previous ? { base_revision: previous.revision } : { parent_key: book.key, title: '図録', id: null }
  const response = await page.request.post(base + (previous ? editPath(previous.entry.key) : createPath), {
    headers: { ...headers(base), 'Content-Type': 'application/msgpack' },
    data: Buffer.from(bindings.encode_write(previous ? 'update' : 'create', { ...command, body, request_id: randomUUID() })),
  })
  expect(response.status()).toBe(200)
  return bindings.decode('saveReceipt', await response.body()) as SaveReceipt
}

export async function seedImageDocument(page: Page, base: string, paddedSize?: number) {
  const bytes = png(paddedSize)
  const upload = await page.request.post(base + '/api/v1/images', {
    headers: headers(base),
    multipart: {
      request_id: randomUUID(), id: 'portrait', display_name: '縦長', description: '',
      file: { name: 'portrait.png', mimeType: 'image/png', buffer: bytes },
    },
  })
  expect(upload.status()).toBe(201)
  const image = await upload.json() as AccountImage
  const body = documentBody(image.key)
  const saved = await saveImageDocument(page, base, body)
  return { image, bytes, body, saved }
}
