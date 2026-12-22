import { randomUUID } from 'node:crypto'
import { expect, type Locator, type Page, type Response } from '@playwright/test'
import { imageUrl, type ImageList } from '../../src/images/types.ts'
import type { Entry, SaveReceipt } from '../../src/reader/types.ts'
import { button } from './auth-helpers.ts'
import { seedImageDocument } from './document-resource-fixture.ts'
import {
  article, book, edit, editPath, entry, form, header, life, money, read, register, seedTags, snapshot, test, wire,
} from './editor-library.ts'
import { startHarness } from './harness.ts'
import { displayNumber, replaceBody, seedDirectInputs, seedLinkedInputs, seedReferences, seedTableImport, sourceText } from './reference-library.ts'

const viewport = { width: 1720, height: 1100 }
test.use({ viewport })

const uploads = '/api/v1/document-uploads'
const dialog = (page: Page) => page.getByRole('dialog')
const menu = (page: Page, name: string) => page.getByRole('menuitem', { name, exact: true })
const workshop = (page: Page) => page.getByRole('combobox', { name: 'WorkShop', exact: true })
const row = (page: Page, title: string) => entry(page.getByRole('list', { name: /の文書ツリー$/ }), title)
const catalog = (page: Page, key: string) => read(page, '/api/v1/workshops/' + key + '/tree', 'tree')
const tags = async (page: Page, key: string) =>
  (await read(page, '/api/v1/document-header?key=' + key, 'documentHeader')).tags

function post(page: Page, path: string | RegExp) {
  return page.waitForResponse(response => {
    const url = new URL(response.url()).pathname
    return response.request().method() === 'POST' && (typeof path === 'string' ? url === path : path.test(url))
  }, { timeout: 30_000 })
}

async function successfulPost(page: Page, path: string) {
  const response = await post(page, path)
  expect(response.ok(), path + ' HTTP ' + response.status()).toBe(true)
  return response
}

async function openTransferredImport(page: Page, expectedSource: string) {
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === '/api/v1/reference-sources'
      && r.request().method() === 'QUERY', { timeout: 30_000 }),
    row(page, money.title).dblclick(),
  ])
  expect(response.status()).toBe(200)
  expect(response.request().postDataJSON().keys).toEqual([expectedSource])
  return article(page, money.title)
}

async function background(page: Page) {
  await page.getByLabel('文書ツリーの操作', { exact: true }).press('Shift+F10')
}

async function create(page: Page, kind: 'WorkShop' | 'Book', title: string, id: string) {
  await background(page)
  await menu(page, '新規文書の作成').hover()
  await menu(page, '新規' + kind + 'の作成').click()
  await dialog(page).getByLabel('タイトル').fill(title)
  await dialog(page).getByLabel(/^ID/).fill(id)
  await button(dialog(page), '作成').click()
  await expect(dialog(page)).toBeHidden()
  if (kind === 'WorkShop') {
    await expect(workshop(page).locator('option:checked')).toHaveText(title)
    const empty = page.getByText('文書はありません。', { exact: true })
    await expect(empty.or(page.getByRole('list', { name: title + 'の文書ツリー' }))).toBeVisible()
    return workshop(page).inputValue()
  }
  await expect(header(page).getByText(title, { exact: true })).toBeVisible()
  return (await row(page, title).locator('..').getAttribute('data-entry-key'))!
}

async function download(source: Locator, kind: Entry['kind'], include = false) {
  const page = source.page()
  await source.click({ button: 'right' })
  await menu(page, 'ダウンロード').click()
  if (kind !== 'tag') {
    const check = dialog(page).getByRole('checkbox', { name: 'Workshop タグを含める', exact: true })
    await expect(check).not.toBeChecked()
    if (include) await check.check()
  }
  const [file, response] = await Promise.all([
    page.waitForEvent('download', { timeout: 30_000 }), successfulPost(page, '/api/v1/document-downloads'),
    button(dialog(page), 'ダウンロード').click(),
  ])
  expect(response.request().postDataJSON()).toMatchObject({ format: 'ssdf', include_workshop_tags: include })
  expect(file.suggestedFilename()).toMatch(new RegExp('\\.sarc' + kind + '$'))
  // A return trip can have exactly the same suggested filename as the original.
  const path = test.info().outputPath((await response.json()).id + '.sarc' + kind)
  await file.saveAs(path)
  await expect(dialog(page)).toBeHidden()
  return path
}

async function fileInput(page: Page, target?: Locator) {
  if (target) await target.click({ button: 'right' })
  else await background(page)
  await menu(page, 'アップロード').click()
  return dialog(page).getByLabel('文書ファイル', { exact: true })
}

type Preview = {
  plan_id: string | null
  items: { source: string; action: string; can_merge: boolean; conflicts: { key: string }[] }[]
}

async function preview(response: Response): Promise<Preview> {
  expect(response.ok(), 'preview HTTP ' + response.status()).toBe(true)
  return response.json()
}

async function upload(page: Page, path: string, target?: Locator) {
  const input = await fileInput(page, target)
  const [response, first] = await Promise.all([
    successfulPost(page, uploads), post(page, /^\/api\/v1\/document-uploads\/[^/]+\/preview$/), input.setInputFiles(path),
  ])
  expect(response.request().headers()['content-type']).toContain('application/octet-stream')
  // Chromium does not keep the response body of a File-backed POST in its inspector cache.
  const url = new URL(first.url()).pathname.slice(0, -'/preview'.length)
  expect(first.request().postDataJSON().reflect_workshop_tags).toBe(false)
  const plan = await preview(first)
  expect(plan.items.length).toBeGreaterThan(0)
  return { url, plan }
}

async function apply(page: Page, url: string, plan: Preview) {
  expect(plan.plan_id).toBeTruthy()
  const [response] = await Promise.all([successfulPost(page, url + '/apply'), button(dialog(page), '適用').click()])
  const data = response.request().postDataJSON()
  expect(data).toMatchObject({ plan_id: plan.plan_id, request_id: expect.any(String) })
  const result: { entry: Entry; count: number; changed: string[] } = await response.json()
  await expect(dialog(page)).toBeHidden()
  return { result, data }
}

async function changePlan(page: Page, url: string, change: () => Promise<unknown>) {
  const [response] = await Promise.all([post(page, url + '/preview'), change()])
  return preview(response)
}

async function choose(page: Page, name: string) {
  const panel = dialog(page)
  const select = panel.locator('select').filter({ has: page.getByRole('option', { name, exact: true, includeHidden: true }) })
  const control = panel.getByRole('radio', { name, exact: true }).or(button(panel, name))
  await expect(select.or(control)).toBeVisible()
  if (await select.count()) await select.selectOption({ label: name })
  else await control.click()
}

async function editBook(page: Page, key: string, paragraph: string, heading?: string) {
  await page.locator('[data-entry-key="' + key + '"] > .reader-entry').dblclick()
  await expect(header(page).getByText('観測日誌', { exact: true })).toBeVisible()
  const before = await snapshot(page, key)
  await edit(page, '基本')
  if (!before.body) await button(form(page), '本文を追加').click()
  const body = form(page).getByRole('textbox', { name: '本文', exact: true })
  async function replace(block: Locator, value: string) {
    await block.click()
    await block.evaluate(element => getSelection()!.selectAllChildren(element))
    await page.keyboard.insertText(value)
    await expect(block).toHaveText(value)
  }
  if (heading) await replace(body.locator('h1'), heading)
  await replace(body.locator('p'), paragraph)
  const [saved] = await Promise.all([successfulPost(page, editPath(key)), button(form(page), '保存').click()])
  const receipt = (await wire()).decode('saveReceipt', await saved.body()) as SaveReceipt
  await expect(form(page).locator('footer').getByRole('status')).toContainText('作業版 ' + receipt.revision)
  await button(form(page), '閲覧に戻る').click()
  await expect(article(page, '観測日誌')).toContainText(paragraph)
  return (await snapshot(page, key)).body!
}

test('Bookを別WorkShopで編集し、再ダウンロードしたSSDFの競合を解決して元のBookにマージする', async ({ page, library }) => {
  const original = await workshop(page).inputValue()
  const key = await create(page, 'Book', '観測日誌', 'observations')
  const base = await editBook(page, key, '観測開始', '夜空の記録')
  const outbound = await download(header(page).getByText('観測日誌', { exact: true }), 'book')
  const destination = await create(page, 'WorkShop', '校正室', 'proofs')
  const first = await upload(page, outbound)
  const { result: copy } = await apply(page, first.url, first.plan)
  expect(copy.entry.workshop).toBe(destination)
  expect(copy.entry.key).not.toBe(key)
  expect((await snapshot(page, copy.entry.key)).body).toEqual(base)

  const incoming = await editBook(page, copy.entry.key, '満月を観測')
  const inbound = await download(row(page, '観測日誌'), 'book')
  await workshop(page).selectOption(original)
  await editBook(page, key, '新月を観測', '原稿側の見出し')
  const { url, plan } = await upload(page, inbound)
  expect(plan.items).toHaveLength(1)
  expect(plan.items[0]).toMatchObject({ source: copy.entry.key, can_merge: true })
  const merge = plan.items[0].action === 'merge' ? plan : await changePlan(page, url, () => choose(page, 'マージ'))
  expect(merge.plan_id).toBeNull()
  expect(merge.items[0].conflicts).toHaveLength(1)
  await expect(button(dialog(page), '適用')).toBeDisabled()
  await expect(dialog(page)).toContainText('満月を観測')
  await expect(dialog(page)).toContainText('新月を観測')
  const resolved = await changePlan(page, url, () => choose(page, 'アップロードの内容'))
  const { result, data } = await apply(page, url, resolved)
  expect(result).toMatchObject({ entry: { key, workshop: original }, count: 1, changed: [key] })
  const merged = await snapshot(page, key)
  const expected = structuredClone(incoming)
  expected['doc-root'].heading.title = '原稿側の見出し'
  expect(merged.body).toEqual(expected)
  expect((await snapshot(page, copy.entry.key)).body).toEqual(incoming)

  const replay = await page.request.post(library.url + url + '/apply', {
    headers: { Origin: library.url, 'X-SousARC-CSRF': '1' }, data,
  })
  expect(replay.ok()).toBe(true)
  expect(await replay.json()).toEqual(result)
  expect(await snapshot(page, key)).toEqual(merged)
  await page.reload()
  await row(page, '観測日誌').dblclick()
  await expect(article(page, '観測日誌')).toContainText('満月を観測')
  await expect(article(page, '観測日誌').getByRole('heading', { level: 1 })).toHaveText('原稿側の見出し')
})

test('Bookの全子孫と付与タグを転送し、Workshopタグを除外・Bookに変換・反映する', async ({ page, library }) => {
  const source = await seedTags(page, library)
  const global = source.entries.find(item => item.scope === 'global')!
  const local = source.entries.find(item => item.scope === 'book')!
  const plain = await download(row(page, book.title), 'book')
  const bundled = await download(row(page, book.title), 'book', true)

  for (const [mode, id] of [['除外', 'tags-omit'], ['変換', 'tags-convert'], ['反映', 'tags-keep']]) {
    await test.step(mode, async () => {
      const destination = await create(page, 'WorkShop', 'タグ' + mode, id)
      const { url, plan } = await upload(page, mode === '除外' ? plain : bundled)
      await expect(dialog(page)).toContainText('同梱の Workshop タグ（' + (mode === '除外' ? 0 : 1) + '件）')
      const reflect = dialog(page).getByRole('checkbox', { name: 'Workshop タグを反映する', exact: true })
      await expect(reflect).not.toBeChecked()
      const chosen = mode === '反映' ? await changePlan(page, url, () => reflect.check()) : plan
      const { result } = await apply(page, url, chosen)
      const root = result.entry.key
      const { entries } = await catalog(page, destination)
      const pages = entries.filter(item => item.kind === 'page')
      expect(pages).toHaveLength(source.entries.filter(item => item.kind === 'page').length)
      for (const original of source.entries.filter(item => item.kind === 'page')) {
        const child = pages.find(item => item.id === original.id)!
        const parent = source.entries.find(item => item.key === original.parent)!
        expect(child.key).not.toBe(original.key)
        expect(child.parent).toBe(entries.find(item => item.id === parent.id)!.key)
      }
      const assigned = await tags(page, root)
      expect(assigned).toContainEqual(global)
      expect(assigned).toContainEqual(expect.objectContaining({ title: local.title, scope: 'book', parent: root }))
      const shared = assigned.filter(item => item.title === '共有タグ')
      if (mode === '除外') {
        expect(shared).toHaveLength(0)
        expect(entries.some(item => item.title === '共有タグ')).toBe(false)
      } else {
        expect(shared).toMatchObject([{
          workshop: destination, scope: mode === '変換' ? 'book' : 'workshop', parent: mode === '変換' ? root : null,
        }])
      }
    })
  }
})

test('Page単独で子孫をBookに追加し、単独Tagは追加先に合わせて範囲を変える', async ({ page, library }) => {
  const source = await seedTags(page, library)
  const local = source.entries.find(item => item.scope === 'book')!
  const subtree = await download(row(page, life.title), 'page')
  const tag = await download(row(page, local.title), 'tag')
  const destination = await create(page, 'WorkShop', '設定資料', 'references')
  const parent = await create(page, 'Book', '生態調査', 'survey')
  const pages = await upload(page, subtree, row(page, '生態調査'))
  const { result } = await apply(page, pages.url, pages.plan)
  expect(result.entry).toMatchObject({ kind: 'page', parent, workshop: destination, title: life.title })
  expect(result.entry.key).not.toBe(life.key)
  expect((await snapshot(page, result.entry.key)).body).toEqual((await snapshot(page, life.key)).body)
  await expect(row(page, 'スプライトの子育て')).toBeVisible()
  const added = (await catalog(page, destination)).entries.filter(item => item.kind === 'page')
  expect(added).toHaveLength(2)
  expect(added).toContainEqual(expect.objectContaining({ title: 'スプライトの子育て', parent: result.entry.key }))

  const toWorkshop = await upload(page, tag)
  const shared = await apply(page, toWorkshop.url, toWorkshop.plan)
  expect(shared.result.entry).toMatchObject({ title: local.title, scope: 'workshop', parent: null, workshop: destination })
  const toBook = await upload(page, tag, row(page, '生態調査'))
  const attached = await apply(page, toBook.url, toBook.plan)
  expect(attached.result.entry).toMatchObject({ title: local.title, scope: 'book', parent, workshop: destination })
  expect(new Set([local.key, shared.result.entry.key, attached.result.entry.key]).size).toBe(3)
})

test('旧ZIPを拒否し、プレビューを取り消した後は同じプランを適用できない', async ({ page, library }) => {
  const path = await download(row(page, book.title), 'book')
  const destination = await create(page, 'WorkShop', '受取箱', 'inbox')
  const before = await catalog(page, destination)
  const input = await fileInput(page)
  const [invalid] = await Promise.all([post(page, uploads), input.setInputFiles({
    name: 'fake.sarcbook', mimeType: 'application/octet-stream',
    buffer: Buffer.from('504b0506' + '00'.repeat(18), 'hex'),
  })])
  expect(invalid.status()).toBe(415)
  await expect(dialog(page).getByRole('alert')).toBeVisible()
  await button(dialog(page), 'キャンセル').click()
  await expect(dialog(page)).toBeHidden()

  const { url, plan } = await upload(page, path)
  expect(plan.plan_id).toBeTruthy()
  expect(await catalog(page, destination)).toEqual(before)
  const [cancel] = await Promise.all([post(page, url + '/cancel'), button(dialog(page), 'キャンセル').click()])
  expect(cancel.status()).toBe(204)
  await expect(dialog(page)).toBeHidden()
  const expired = await page.request.post(library.url + url + '/apply', {
    headers: { Origin: library.url, 'X-SousARC-CSRF': '1' }, data: { plan_id: plan.plan_id, request_id: randomUUID() },
  })
  expect(expired.status()).toBe(404)
  expect(await catalog(page, destination)).toEqual(before)
})

test('別環境の別所有者へ画像入りPageを転送し、表・折りたたみを含む全参照と原本を確認する', async ({ page, library, browser }, info) => {
  const { image, bytes, saved } = await seedImageDocument(page, library.url)
  await page.reload()
  const path = await download(row(page, saved.entry.title), 'page')
  const original = await snapshot(page, saved.entry.key)
  const other = await startHarness(info.project.name as Parameters<typeof startHarness>[0], { emailDelivery: false })
  try {
    const recipient = await browser.newPage({ ignoreHTTPSErrors: true, viewport })
    try {
      await register(recipient, other.url, 'illustrator')
      await expect(recipient.getByText('WorkShopはありません。')).toBeVisible()
      await create(recipient, 'WorkShop', '観測所', 'observatory')
      await create(recipient, 'Book', '星の記録', 'stars')
      const requests: string[] = []
      recipient.on('request', request => {
        const path = new URL(request.url()).pathname
        if (path.startsWith('/api/v1/images/')) requests.push(path)
      })
      const { url, plan } = await upload(recipient, path, row(recipient, '星の記録'))
      await expect(dialog(recipient)).toContainText('画像 1件')
      const images = async (): Promise<ImageList> => (await recipient.request.get(other.url + '/api/v1/images')).json()
      expect((await images()).images).toHaveLength(0)
      expect(requests).toEqual([])
      const { result } = await apply(recipient, url, plan)
      const list = await images()
      expect(list.images).toHaveLength(1)
      const key = list.images[0].key
      const imported = await snapshot(recipient, result.entry.key)
      const expected = JSON.stringify(original.body, (field, value) =>
        field === 'image_key' && value === image.key ? key : value)
      expect(imported.body).toEqual(JSON.parse(expected))
      const asset = await recipient.request.get(other.url + imageUrl(key))
      expect(asset.status()).toBe(200)
      expect(await asset.body()).toEqual(bytes)
      await row(recipient, saved.entry.title).dblclick()
      const cover = article(recipient, saved.entry.title).getByRole('img', { name: '表紙', exact: true })
      await expect(cover).toHaveAttribute('src', imageUrl(key))
      await expect(cover).toHaveJSProperty('naturalHeight', 2048)
    } finally {
      await recipient.close()
    }
  } finally {
    await other.close()
  }
})

test('別の来歴で同名のBookは反映方法を選ぶまで確定せず、別名で追加すると既存のBookを保持する', async ({ page, library: _library }) => {
  await create(page, 'Book', '取材記録', 'interviews')
  const file = await download(row(page, '取材記録'), 'book')
  const destination = await create(page, 'WorkShop', '編集室', 'editorial')
  const original = await create(page, 'Book', '取材記録', 'interviews')
  const before = await snapshot(page, original)
  const { url, plan } = await upload(page, file)
  expect(plan.items[0]).toMatchObject({ action: 'conflict', can_merge: false })
  expect(plan.plan_id).toBeNull()
  await expect(button(dialog(page), '適用')).toBeDisabled()
  await expect(dialog(page).getByRole('radio', { name: 'マージ', exact: true })).toBeDisabled()
  await changePlan(page, url, () => choose(page, '別名で追加'))
  const renamed = await changePlan(page, url, () => dialog(page).getByLabel('新しいタイトル').fill('取材記録 第二版'))
  const { result } = await apply(page, url, renamed)
  expect(result.entry).toMatchObject({ title: '取材記録 第二版', id: 'interviews-2', workshop: destination })
  expect(result.entry.key).not.toBe(original)
  expect(await snapshot(page, original)).toEqual(before)
  await expect(row(page, '取材記録 第二版')).toBeVisible()
})

test('表関数のあるBookを転送し、輸入した表は転送先の入力を使って再計算する', async ({ page, library: _ }) => {
  const { source } = await seedTableImport(page)
  const archive = await download(row(page, book.title), 'book')
  const target = await create(page, 'WorkShop', '計算の複製先', 'copy-formulas')
  const { url, plan } = await upload(page, archive)
  await apply(page, url, plan)
  const { entries } = await catalog(page, target)
  const copied = entries.find(item => item.title === life.title)!
  expect(copied.key).not.toBe(life.key)
  expect((await snapshot(page, copied.key)).body).toEqual(source)
  const changed = structuredClone(source)
  const table = changed['doc-root'].children[0]
  if (table.type !== 'table') throw new Error('expected the input table')
  const age = table.body.rows[2].cols[1]
  if (age.type !== 'table_cell' || age.children[0].type !== 'text') throw new Error('expected the age of Mica')
  age.children[0].text = '40'
  await replaceBody(page, copied.key, changed)
  const body = await openTransferredImport(page, copied.key)
  const cells = body.locator('[data-reference="import"]').getByRole('cell')
  await expect(cells.nth(0)).toHaveText('24')
  await expect(cells.nth(1)).toHaveText('40')
  await expect(cells.nth(6)).toHaveText('94')
  expect((await snapshot(page, life.key)).body).toEqual(source)
})

test('参照を含むBookを転送し、プレビューでは取得せず、適用後はコピーした文書から読み直す', async ({ page, library: _ }) => {
  const { source, destination } = await seedReferences(page)
  const archive = await download(row(page, book.title), 'book')
  const target = await create(page, 'WorkShop', '複製先', 'copy-references')
  const queried: string[][] = []
  page.on('request', request => {
    if (new URL(request.url()).pathname === '/api/v1/reference-sources' && request.method() === 'QUERY') {
      queried.push(request.postDataJSON().keys)
    }
  })
  const { url, plan } = await upload(page, archive)
  const select = dialog(page).getByRole('combobox', { name: /反映する文書/ })
  await select.selectOption(life.key)
  await expect(dialog(page)).toContainText('輸出　隊員の資料')
  await select.selectOption(money.key)
  const preview = dialog(page).getByRole('region', { name: '追加する内容' })
  for (const label of ['目次', '輸入', '取寄', 'スニペット']) {
    await expect(preview).toContainText('［' + label + '］')
  }
  await expect(preview).not.toContainText(sourceText)
  await expect(preview).not.toContainText(displayNumber)
  await apply(page, url, plan)
  expect(queried).toEqual([])

  const { entries } = await catalog(page, target)
  const copied = entries.find(item => item.title === life.title)!
  const chapter = entries.find(item => item.title === money.title)!
  expect(copied.key).not.toBe(life.key)
  expect(chapter.key).not.toBe(money.key)
  expect((await snapshot(page, copied.key)).body).toEqual(source)
  // Each destination must point into the new Book. Export IDs and block keys remain stable.
  const expected = structuredClone(destination)
  const section = expected['doc-root'].children[1]
  if (section.type !== 'section') throw new Error('expected a section')
  for (const node of section.children) {
    if (node.type === 'block_reference') node.ref.document = copied.key
  }
  expect((await snapshot(page, chapter.key)).body).toEqual(expected)
  const body = await openTransferredImport(page, copied.key)
  await expect(body.locator('[data-reference="import"]')).toContainText(sourceText)
  await expect(body.locator('[data-reference="retrieve"]').getByRole('cell')).toHaveText(displayNumber)
  await expect(body.locator('[data-reference="snippet"]').getByRole('link')).toHaveAttribute('href', 'sarcdoc:' + copied.key)
  expect(queried.flat()).toEqual([copied.key])
})

test('v13 の文中取寄とセルの輸入を一緒に転送し、同梱した原文で照合し直す', async ({ page, library: _ }) => {
  const { source, reader } = await seedLinkedInputs(page)
  const paragraph = reader['doc-root'].children[0]
  if (paragraph.type !== 'paragraph') throw new Error('paragraph')
  const target = { kind: 'range', parent: 'Cell000009A',
    start: { key: 'Cell000008A', offset: 1 }, end: { key: 'Cell000008A', offset: 4 } } as const
  const ssdf = await wire()
  const basis = ssdf.range_basis(life.key, source, target)
  paragraph.children[1] = { type: 'inline_reference', key: 'inline0000A', ref: { kind: 'retrieve', document: life.key, target, basis } }
  await replaceBody(page, money.key, reader)
  const archive = await download(row(page, book.title), 'book')
  const destination = await create(page, 'WorkShop', '部分参照の複製先', 'copy-partial')
  const queried: string[] = []
  page.on('request', request => {
    if (new URL(request.url()).pathname === '/api/v1/reference-sources' && request.method() === 'QUERY') {
      queried.push(...request.postDataJSON().keys)
    }
  })
  const { url, plan } = await upload(page, archive)
  await dialog(page).getByRole('combobox', { name: /反映する文書/ }).selectOption(money.key)
  const preview = dialog(page).getByRole('region', { name: '追加する内容' })
  await expect(preview).toContainText('［取寄］')
  await expect(preview).toContainText('［輸入］')
  await expect(preview).not.toContainText('ery')
  await expect(preview.getByRole('cell').last()).toContainText('［関数］')
  await apply(page, url, plan)
  expect(queried).toEqual([])
  const { entries } = await catalog(page, destination)
  const copied = entries.find(item => item.title === life.title)!
  const chapter = entries.find(item => item.title === money.title)!
  const fresh = ssdf.range_basis(copied.key, source, target)
  expect(fresh).not.toBe(basis)
  const expected = JSON.parse(JSON.stringify(reader).replaceAll(life.key, copied.key).replace(basis, fresh))
  expect((await snapshot(page, chapter.key)).body).toEqual(expected)
  const body = await openTransferredImport(page, copied.key)
  await expect(body.locator('[data-reference="retrieve"]')).toContainText('ery')
  await expect(body.locator('[data-reference="import"]')).toContainText('72')
  await expect(body.getByRole('cell').last()).toHaveText('73')
  expect([...new Set(queried)]).toEqual([copied.key])
})

test('v15 の式に結び付けた輸入と取寄を転送し、複製した原文だけで再計算する', async ({ page, library: _ }) => {
  const { source, reader } = await seedDirectInputs(page)
  const paragraph = reader['doc-root'].children[0]
  if (paragraph.type !== 'paragraph') throw new Error('paragraph')
  const target = { kind: 'range', parent: 'Cell000009A',
    start: { key: 'Cell000008A', offset: 1 }, end: { key: 'Cell000008A', offset: 4 } } as const
  const ssdf = await wire()
  const basis = ssdf.range_basis(life.key, source, target)
  paragraph.children.push({ type: 'inline_function', key: 'region0002A', outputs: [
    { key: 'output0002A', kind: 'text', formula: { language_version: 4, source: 'selected().text()',
      input: { kind: 'retrieve', document: life.key, target, basis } } },
  ] })
  await replaceBody(page, money.key, reader)
  const archive = await download(row(page, book.title), 'book')
  const destination = await create(page, 'WorkShop', '式と入力の複製先', 'copy-direct')
  const queried: string[] = []
  page.on('request', request => {
    if (new URL(request.url()).pathname === '/api/v1/reference-sources' && request.method() === 'QUERY') {
      queried.push(...request.postDataJSON().keys)
    }
  })
  const { url, plan } = await upload(page, archive)
  await dialog(page).getByRole('combobox', { name: /反映する文書/ }).selectOption(money.key)
  const preview = dialog(page).getByRole('region', { name: '追加する内容' })
  await expect(preview.locator('[data-anchor="output0000A"]')).toHaveText('［輸入］selected().number() + 1')
  await expect(preview.getByRole('cell')).toHaveText('［取寄］selected().inner()')
  await expect(preview.locator('[data-anchor="output0001A"]')).toHaveText('［取寄］selected().blocks()')
  await expect(preview.locator('[data-anchor="output0002A"]')).toHaveText('［取寄］selected().text()')
  await expect(preview.locator('.formula-error, .formula-pending')).toHaveCount(0)
  const cell = preview.getByRole('cell')
  await cell.getByRole('button', { name: '取寄の指定' }).click()
  await expect(cell).toContainText('Cell000012A')
  await expect(cell).not.toContainText(life.key)
  await expect(preview).not.toContainText('Beryllium')
  await apply(page, url, plan)
  expect(queried).toEqual([])
  const { entries } = await catalog(page, destination)
  const copied = entries.find(item => item.title === life.title)!
  const chapter = entries.find(item => item.title === money.title)!
  const fresh = ssdf.range_basis(copied.key, source, target)
  expect(fresh).not.toBe(basis)
  const expected = JSON.parse(JSON.stringify(reader).replaceAll(life.key, copied.key).replace(basis, fresh))
  expect((await snapshot(page, chapter.key)).body).toEqual(expected)
  const changed = structuredClone(source)
  const table = changed['doc-root'].children[2]
  if (table.type !== 'table') throw new Error('table')
  const age = table.body.rows[1].cols[1]
  if (age.type !== 'table_cell' || age.children[0].type !== 'strong' ||
      age.children[0].children[0].type !== 'text') throw new Error('age')
  age.children[0].children[0].text = '25'
  await replaceBody(page, copied.key, changed)
  const body = await openTransferredImport(page, copied.key)
  await expect(body.locator('[data-anchor="output0000A"]')).toHaveText('74')
  await expect(body.locator('[data-anchor="output0001A"]')).toContainText('Beryllium')
  await expect(body.locator('[data-anchor="output0002A"]')).toHaveText('ery')
  await expect(body.locator('[data-anchor="result0000A"] strong')).toHaveText('25')
  expect([...new Set(queried)]).toEqual([copied.key])
  expect((await snapshot(page, life.key)).body).toEqual(source)
})
