import assert from 'node:assert/strict'
import { test, type TestContext } from 'node:test'
import { deleteImage, imageErrorMessage, listImages, saveImageMetadata, uploadImage } from '../src/images/imageLibraryApi.ts'
import {
  appendImagePage, formatImageBytes, imageFileProblem, imageMetadataInput, imageMetadataProblem,
  initialImageMetadata, replaceListedImage,
} from '../src/images/imageLibraryModel.ts'
import { imageDeletedEvent, type AccountImage, type ImageList } from '../src/images/types.ts'

const image: AccountImage = {
  key: '019b2a41-72c4-7000-8000-123456789abc',
  id: 'a-b_C1', display_name: '鳥', description: '',
  media_type: 'image/png', size_bytes: 1024, width: 3, height: 2,
  created_at: 1_765_000_000, revision: 'version/1',
}
const list: ImageList = {
  images: [image], used_bytes: 1024, reserved_bytes: 0, quota_bytes: 268435456,
  max_upload_bytes: 33554432, next_cursor: 'page+2/==',
}
const signal = new AbortController().signal

function installGlobal(t: TestContext, name: 'window' | 'XMLHttpRequest', value: unknown) {
  const previous = Object.getOwnPropertyDescriptor(globalThis, name)
  Object.defineProperty(globalThis, name, { configurable: true, value })
  t.after(() => {
    if (previous) Object.defineProperty(globalThis, name, previous)
    else Reflect.deleteProperty(globalThis, name)
  })
}

test('checks the ID, one-line display name and both limits using the supplied width measurement', async () => {
  // The UI supplies the shared SSDF measurement worker.
  const measure = async (value: string) => value.replaceAll('鳥', 'aa').length
  const fields = imageMetadataInput(image)
  assert.deepEqual(fields, { id: image.id, display_name: image.display_name, description: '' })
  for (const id of ['', 'a/b', '文字', 'a\n', 'x'.repeat(33)]) {
    assert.match(await imageMetadataProblem({ ...fields, id }, measure), /画像 ID/)
  }
  assert.match(await imageMetadataProblem({ ...fields, display_name: '　 ' }, measure), /画像名を入力/)
  for (const separator of ['\r', '\n', '\u000b', '\u000c', '\u0085', '\u2028', '\u2029']) {
    assert.match(await imageMetadataProblem({ ...fields, display_name: '鳥' + separator + '鳥' }, measure), /1行/)
  }
  assert.equal(await imageMetadataProblem({
    id: 'a'.repeat(32), display_name: '鳥'.repeat(30), description: '鳥'.repeat(300),
  }, measure), '')
  assert.equal(await imageMetadataProblem({ ...fields, description: '鳥\n鳥' }, measure), '')
  assert.match(await imageMetadataProblem({ ...fields, display_name: '鳥'.repeat(31) }, measure), /60/)
  assert.match(await imageMetadataProblem({ ...fields, description: '鳥'.repeat(301) }, measure), /600/)
  assert.match(await imageMetadataProblem(fields, async () => { throw Error('Wasm failure') }), /長さを確認できません/)
})

test('suggests valid metadata per file and screens file format, size and empty content', () => {
  const long = 'a'.repeat(40)
  const ids = new Set([long.slice(0, 32), long.slice(0, 30) + '-2', 'image'])
  assert.equal(initialImageMetadata(long + '.JPG', ids).id, long.slice(0, 30) + '-3')
  assert.deepEqual(initialImageMetadata('白い\n鳥.png', ids), { id: 'image-2', display_name: '白い 鳥', description: '' })
  assert.equal(imageFileProblem(new File(['data'], 'x.png', { type: 'image/png' }), 4), '')
  assert.equal(imageFileProblem(new File(['data'], 'x.JPEG'), undefined), '')
  assert.equal(imageFileProblem(new File(['data'], 'x.webp', { type: 'application/octet-stream' }), 4), '')
  assert.match(imageFileProblem(new File(['data'], 'x.png', { type: 'text/html' }), 4), /形式/)
  assert.match(imageFileProblem(new File([], 'x.png'), 4), /空/)
  assert.match(imageFileProblem(new File(['data'], 'x.png', { type: 'image/png' }), 3), /上限/)
  assert.equal(formatImageBytes(512), '512 B')
  assert.equal(formatImageBytes(1024 ** 2 * 1.5), '1.5 MiB')
  assert.equal(formatImageBytes(1024 ** 3), '1 GiB')
})

test('merges pages by image key and retains the latest usage and metadata', () => {
  const other = { ...image, key: 'second-key', id: 'second' }
  const changed = { ...image, revision: '2', display_name: '新しい名前' }
  const page2 = { ...list, images: [changed, other], used_bytes: 2048, reserved_bytes: 20, next_cursor: null }
  const combined = appendImagePage(list, page2)
  assert.deepEqual(combined, page2)
  assert.deepEqual(replaceListedImage(combined, { ...other, description: '追加' })?.images,
    [changed, { ...other, description: '追加' }])
  assert.deepEqual(replaceListedImage(list, other), list)
})

test('reads search and cursor with cookies and sends revision and CSRF for metadata and deletion', async t => {
  const requests: { url: string; options: RequestInit }[] = []
  const updated = { ...image, display_name: '変更後', revision: 'version/2' }
  const events = new EventTarget()
  const deleted: string[] = []
  events.addEventListener(imageDeletedEvent, event => deleted.push((event as CustomEvent<string>).detail))
  installGlobal(t, 'window', events)
  t.mock.method(globalThis, 'fetch', async (url: string, options: RequestInit) => {
    requests.push({ url, options })
    if (url.endsWith('/metadata')) return Response.json(updated)
    if (url.endsWith('/delete')) return new Response(null, { status: 204 })
    return Response.json(list)
  })
  assert.deepEqual(await listImages('鳥 & 羽', list.next_cursor!, signal), list)
  const url = new URL(requests[0].url, 'https://sousarc.test')
  assert.equal(url.pathname, '/api/v1/images')
  assert.equal(url.searchParams.get('q'), '鳥 & 羽')
  assert.equal(url.searchParams.get('cursor'), list.next_cursor)
  const fields = imageMetadataInput(updated)
  assert.deepEqual(await saveImageMetadata(image, fields, signal), updated)
  await deleteImage(updated, signal)
  for (const { options } of requests) {
    assert.equal(options.credentials, 'same-origin')
    assert.equal(options.cache, 'no-store')
    assert.equal(options.signal, signal)
  }
  assert.deepEqual(requests.slice(1).map(({ url: path, options }) => {
    assert.equal(options.method, 'POST')
    assert.equal(new Headers(options.headers).get('X-SousARC-CSRF'), '1')
    assert.equal(new Headers(options.headers).get('Content-Type'), 'application/json')
    return [path, JSON.parse(String(options.body))]
  }), [
    ['/api/v1/images/' + image.key + '/metadata', { ...fields, revision: 'version/1' }],
    ['/api/v1/images/' + image.key + '/delete', { revision: 'version/2' }],
  ])
  assert.deepEqual(deleted, [image.key])
})

test('reports API errors in Japanese and only dispatches deletion after a 204', async t => {
  const events = new EventTarget()
  let eventCount = 0
  events.addEventListener(imageDeletedEvent, () => eventCount++)
  events.addEventListener('sousarc-session-expired', () => eventCount++)
  installGlobal(t, 'window', events)
  let response: Response
  t.mock.method(globalThis, 'fetch', async () => response)
  for (const [code, message] of [
    ['invalid_request', /入力内容/], ['invalid_image', /画像を読み込めません/], ['too_large', /上限/],
    ['quota_exceeded', /保存容量/], ['duplicate_id', /画像 ID/], ['conflict', /最新の情報/],
    ['not_found', /見つかりません/], ['unavailable', /利用できません/], ['unknown', /利用できません/],
  ] as const) {
    response = Response.json({ error: code }, { status: 409 })
    await assert.rejects(deleteImage(image, signal), error => {
      assert.match(imageErrorMessage(error), message)
      return true
    })
  }
  response = Response.json({ error: 'private-image' }, { status: 500 })
  await assert.rejects(deleteImage(image, signal), error => !JSON.stringify(error).includes('private-image')
    && imageErrorMessage(error).includes('時間をおいて'))
  response = Response.json({ error: 'unauthenticated' }, { status: 401 })
  await assert.rejects(listImages('', undefined, signal), /ログイン/)
  response = Response.json({}, { status: 200 })
  await assert.rejects(deleteImage(image, signal), /通信/)
  assert.equal(eventCount, 1)
})

class FakeUpload {
  static sent: FakeUpload[] = []
  upload: { onprogress?: (event: Pick<ProgressEvent, 'loaded' | 'total' | 'lengthComputable'>) => void } = {}
  headers = new Headers()
  method = ''
  url = ''
  responseType = ''
  form?: FormData
  status = 0
  response: unknown
  onload?: () => void
  onerror?: () => void
  onabort?: () => void

  open(method: string, url: string) {
    this.method = method
    this.url = url
  }

  setRequestHeader(name: string, value: string) {
    this.headers.set(name, value)
  }

  send(form: FormData) {
    this.form = form
    FakeUpload.sent.push(this)
  }

  abort() {
    this.onabort?.()
  }

  complete(status: number, response: unknown) {
    this.status = status
    this.response = response
    this.onload?.()
  }
}

test('sends each file as multipart and keeps the same request ID on retry', async t => {
  FakeUpload.sent = []
  installGlobal(t, 'XMLHttpRequest', FakeUpload)
  const progress: (number | undefined)[] = []
  const file = new File(['image bytes'], 'bird.png', { type: 'image/png' })
  const id = '2fb81567-9348-4301-9666-a696ccf894f2'
  const fields = imageMetadataInput(image)
  const send = () => uploadImage(id, file, fields, signal, percent => progress.push(percent))
  const failed = send()
  FakeUpload.sent[0].upload.onprogress?.({ loaded: 2, total: 5, lengthComputable: true })
  FakeUpload.sent[0].upload.onprogress?.({ loaded: 3, total: 0, lengthComputable: false })
  FakeUpload.sent[0].onerror?.()
  await assert.rejects(failed, /通信/)
  const retry = send()
  FakeUpload.sent[1].upload.onprogress?.({ loaded: 5, total: 5, lengthComputable: true })
  FakeUpload.sent[1].complete(201, image)
  assert.deepEqual(await retry, image)
  assert.deepEqual(progress, [40, undefined, 100])
  for (const xhr of FakeUpload.sent) {
    assert.equal(xhr.method, 'POST')
    assert.equal(xhr.url, '/api/v1/images')
    assert.equal(xhr.responseType, 'json')
    assert.equal(xhr.headers.get('X-SousARC-CSRF'), '1')
    assert.equal(xhr.headers.get('Content-Type'), null)
    assert.deepEqual(Object.fromEntries(xhr.form!), { request_id: id, ...fields, file })
  }
})

test('reports upload size rejection without a JSON body and aborts a pending upload', async t => {
  FakeUpload.sent = []
  installGlobal(t, 'XMLHttpRequest', FakeUpload)
  const controller = new AbortController()
  const send = () => uploadImage('request', new File(['data'], 'image.png'), imageMetadataInput(image),
    controller.signal, () => {})
  const rejected = send()
  FakeUpload.sent[0].complete(413, null)
  await assert.rejects(rejected, /上限/)
  const aborted = send()
  controller.abort()
  await assert.rejects(aborted, { name: 'AbortError' })
  await assert.rejects(send(), { name: 'AbortError' })
  assert.equal(FakeUpload.sent.length, 2)
})

test('normalizes a generic or APNG multipart type without changing the file name or bytes', async t => {
  FakeUpload.sent = []
  installGlobal(t, 'XMLHttpRequest', FakeUpload)
  for (const [name, type, expected] of [
    ['sample.JPEG', '', 'image/jpeg'], ['資料.webp', 'application/octet-stream', 'image/webp'],
    ['sample.apng', 'image/apng', 'image/png'],
  ]) {
    const file = new File(['original bytes'], name, { type })
    const result = uploadImage('request', file, imageMetadataInput(image), signal, () => {})
    const xhr = FakeUpload.sent.at(-1)!
    const sent = xhr.form!.get('file') as File
    assert.equal(sent.name, name)
    assert.equal(sent.type, expected)
    assert.equal(await sent.text(), 'original bytes')
    xhr.complete(201, image)
    await result
  }
})
