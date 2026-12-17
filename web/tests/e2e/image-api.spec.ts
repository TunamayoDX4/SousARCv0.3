import { randomUUID } from 'node:crypto'
import { crc32, deflateSync } from 'node:zlib'
import { expect } from '@playwright/test'
import { test } from './editor-library.ts'

test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off' })

// A legal PNG with a private ancillary chunk so the exact byte limit is
// independent of compression ratio and image dimensions.
function png(bytes?: number) {
  function chunk(type: string, data: Buffer) {
    const buf = Buffer.alloc(data.length + 12)
    buf.writeUInt32BE(data.length)
    buf.write(type, 4)
    data.copy(buf, 8)
    buf.writeUInt32BE(crc32(buf.subarray(4, -4)), buf.length - 4)
    return buf
  }
  const beginning = Buffer.from('89504e470d0a1a0a', 'hex')
  const header = chunk('IHDR', Buffer.from('00000001000000010800000000', 'hex'))
  const pixels = chunk('IDAT', deflateSync(Buffer.from([0, 128])))
  const end = chunk('IEND', Buffer.alloc(0))
  const size = beginning.length + header.length + pixels.length + end.length
  const padding = bytes ? chunk('saRc', Buffer.alloc(bytes - size - 12)) : Buffer.alloc(0)
  return Buffer.concat([beginning, header, padding, pixels, end])
}

test('画像APIの認証・リクエストの再送・画像名の変更と競合', async ({ library, page, request }) => {
  const url = library.url + '/api/v1/images'
  const headers = { Origin: library.url, 'X-SousARC-CSRF': '1' }
  const data = { id: 'image1', display_name: '山', description: '山脈' }
  const multipart = { request_id: randomUUID(), ...data, file: { name: '山.png', mimeType: 'image/png', buffer: png() } }
  expect((await request.get(url)).status()).toBe(401)
  expect((await page.request.post(url, { headers: { Origin: library.url }, multipart })).status()).toBe(403)
  expect((await page.request.post(url, { headers: { ...headers, Origin: 'https://other.invalid' }, multipart })).status()).toBe(403)
  const saved = await page.request.post(url, { headers, multipart })
  expect(saved.status()).toBe(201)
  const original = await saved.json()
  const retry = await page.request.post(url, { headers, multipart })
  expect(await retry.json()).toEqual(original)
  const edited = { ...data, display_name: '朝の山', id: 'mountain', revision: original.revision }
  const metadata = url + '/' + original.key + '/metadata'
  const change = () => page.request.post(metadata, { headers, data: edited })
  expect(await (await change()).json()).toMatchObject({ key: original.key, display_name: edited.display_name, id: 'mountain' })
  expect((await change()).status()).toBe(409)
  const found = await (await page.request.get(url + '?q=MOUN')).json()
  expect(found.images).toHaveLength(1)
  expect(found.used_bytes).toBe(multipart.file.buffer.length)
  expect(found.reserved_bytes).toBe(0)
  expect(found.quota_bytes).toBe(256 * 1024 * 1024)
  expect(found.max_upload_bytes).toBe(32 * 1024 * 1024)
})

test('32 MiB の原本8件で256 MiBに達し、削除後に再登録できる', async ({ library, page }) => {
  test.skip(process.env.SOUSARC_TEST_IMAGE_LIMITS !== '1', '一時領域に 256 MiB を使うため明示的に有効化する')
  const url = library.url + '/api/v1/images'
  const headers = { Origin: library.url, 'X-SousARC-CSRF': '1' }
  const limit = 32 * 1024 * 1024
  const upload = (id: string, buffer: Buffer) => page.request.post(url, { headers, multipart: {
    request_id: randomUUID(), id, display_name: id, description: '', file: { name: 'img.png', mimeType: 'image/png', buffer },
  } })
  const large = png(limit)
  const oversized = await upload('oversized', png(limit + 1))
  expect(oversized.status()).toBe(413)
  let saved
  for (let i = 0; i < 8; i++) {
    const result = await upload('asset' + i, large)
    expect(result.status(), await result.text()).toBe(201)
    saved = await result.json()
  }
  expect((await (await page.request.get(url)).json()).used_bytes).toBe(8 * limit)
  expect(await (await upload('extra', png())).json()).toEqual({ error: 'quota_exceeded' })
  const removed = await page.request.post(url + '/' + saved.key + '/delete', { headers, data: { revision: saved.revision } })
  expect(removed.status()).toBe(204)
  expect((await upload('extra', png())).status()).toBe(201)
})
