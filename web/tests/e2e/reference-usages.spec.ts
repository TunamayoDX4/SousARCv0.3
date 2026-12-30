import { expect, type Page } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import { button } from './auth-helpers.ts'
import { edit, editPath, entry, form, life, money, postDocument, readerTabList, snapshot, test, tree } from './editor-library.ts'
import { exportId, nodeKey, replaceBody, seedReferences } from './reference-library.ts'

test.use({ browserName: 'chromium', trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1160, height: 920 } })

function insertion(export_id: string) {
  return { type: 'block_reference', key: nodeKey(), ref: { kind: 'import', document: life.key, export_id } } as const
}

async function inspect(page: Page) {
  await form(page).getByRole('tab', { name: '参照', exact: true }).click()
  await button(form(page).getByRole('toolbar', { name: '本文の書式' }), '参照元').click()
  return page.getByRole('dialog', { name: '参照元' })
}

test('長い保存題名を表示だけ短縮し、同じ輸出の10か所を挿入キーで開く', async ({ page, library: _ }) => {
  await checkUsagePositions(page)
})

test.describe('指定パス', () => {
  test.use({ publicPath: '/sousarcv3' })
  test('参照の取得後も指定した利用箇所が画面内に残る', async ({ page, library: _ }) => {
    await checkUsagePositions(page)
  })
})

async function checkUsagePositions(page: Page) {
  const { destination } = await seedReferences(page, life.key, false)
  const rows = Array.from({ length: 10 }, () => insertion(exportId))
  destination['doc-root'].children = rows
  const title = '文'.repeat(139731)
  const { revision } = await snapshot(page, money.key)
  expect(await postDocument(page, editPath(money.key), 'update', {
    request_id: randomUUID(), base_revision: revision, title, body: destination,
  })).toBe(200)
  await entry(tree(page), life.title).dblclick()
  await edit(page, '基本')
  for (const { key } of rows.toReversed()) {
    const modal = await inspect(page)
    await expect(modal).toContainText('1文書・10か所')
    await expect(modal.getByRole('listitem')).toHaveCount(10)
    const item = modal.getByRole('listitem').filter({ hasText: key })
    await expect(item.locator('strong')).toHaveText('文'.repeat(256) + '…')
    await button(item, '利用箇所を開く').click()
    const focused = page.locator(`[data-inspection-focus][data-anchor="${key}"]`)
    await expect(focused).toHaveAttribute('aria-busy', 'false')
    await expect(focused).toBeInViewport()
    await readerTabList(page).getByRole('tab', { selected: true }).press('Delete')
    await expect(form(page)).toBeVisible()
  }
  expect((await snapshot(page, money.key)).entry.title).toBe(title)
}

test('輸出候補と利用箇所を独立に送り、解除済みIDを検索して版の変更時に両方を戻す', async ({ page, library: _ }) => {
  const { source, destination } = await seedReferences(page, life.key, false)
  const unused = '01900123-4567-7000-8000-000000000012'
  const definition = source.metadata!.exports![0]
  source.metadata!.exports!.push({ ...definition, id: unused })
  await replaceBody(page, life.key, source)
  const rows = [insertion(exportId), ...Array.from({ length: 52 }, (_, n) =>
    insertion('01900123-4567-7000-8000-' + String(n + 100).padStart(12, '0')))]
  destination['doc-root'].children = rows
  await replaceBody(page, money.key, destination)
  await entry(tree(page), life.title).dblclick()
  await edit(page, '基本')
  const modal = await inspect(page)
  const filter = modal.getByLabel('絞り込み')
  const option = (id: string) => filter.locator(`option[value="${id}"]`)
  const last = rows.at(-1)!
  const id = last.ref.export_id
  await expect(option(exportId)).toContainText(definition.name + '（' + exportId + '）・1か所')
  await expect(option(unused)).toContainText(definition.name + '（' + unused + '）・0か所')
  await filter.selectOption(unused)
  await expect(modal).toContainText('保存済みの利用箇所はありません')
  await filter.selectOption('')
  await button(modal, '次へ').click()
  await expect(modal).toContainText('51〜53 / 53件')
  await button(modal, '次の候補').click()
  await expect(option(id)).toContainText('解除済み')
  await expect(modal).toContainText('51〜53 / 53件')
  await button(modal, '前へ').click()
  await expect(modal).toContainText('1〜50 / 53件')
  await expect(option(id)).toContainText('解除済み')
  await button(modal, '前の候補').click()
  await expect(option(exportId)).toContainText(definition.name)
  await expect(option(id)).toHaveCount(0)
  await modal.getByRole('searchbox', { name: '輸出名またはID' }).fill(id)
  await button(modal, '候補を検索').click()
  await filter.selectOption(id)
  await expect(modal.getByRole('listitem')).toHaveCount(1)
  await expect(modal.getByRole('listitem')).toContainText(last.key)
  await button(modal, '検索を解除').click()
  await expect(filter).toHaveValue(id)
  destination['doc-root'].children = [rows[0]]
  await replaceBody(page, money.key, destination)
  await button(modal, '次の候補').click()
  await expect(modal).toContainText('一覧の版が変わった')
  await expect(filter).toHaveValue('')
  await expect(option(id)).toHaveCount(0)
  await expect(modal.getByRole('listitem')).toContainText(rows[0].key)
})
