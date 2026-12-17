import { expect, type Locator } from '@playwright/test'
import { button } from './auth-helpers.ts'
import { article, edit, editPath, entry, form, life, money, test, tree } from './editor-library.ts'

// 登録時の復旧コードをテスト成果物に残さない。
test.use({ trace: 'off', screenshot: 'off', video: 'off', viewport: { width: 1100, height: 560 } })

const query = '交換札'
const heading = '交換札の仕組み'
const selectedText = '取引の参考資料'
const documentHref = 'sarcdoc:' + money.key
const headingHref = documentHref + '#' + money.anchor
const linkToMoney = (container: Locator, href: string) =>
  container.getByRole('link', { name: money.title, exact: true }).and(container.locator(`a[href="${href}"]`))

async function selectText(block: Locator, collapseToEnd = false) {
  await block.click()
  await block.evaluate((element, atEnd) => {
    const range = document.createRange()
    range.selectNodeContents(element)
    if (atEnd) range.collapse(false)
    const selection = getSelection()!
    selection.removeAllRanges()
    selection.addRange(range)
  }, collapseToEnd)
}

test('内部リンクの検索から文書全体と見出しを選び、保存したリンクで移動する', async ({ page, library, browserName }, info) => {
  test.skip(info.project.name !== 'fjall' || browserName !== 'chromium', 'Fjall と Chromium の受入試験')
  expect(new URL(library.url).protocol).toBe('https:')

  const source = article(page, life.title)
  const target = article(page, money.title)
  const sourceRow = entry(tree(page), life.title)
  const editor = form(page)
  const body = editor.getByRole('textbox', { name: '本文', exact: true })
  const paragraphs = body.locator('section > p')
  const toolbar = editor.getByRole('toolbar', { name: '本文の書式', exact: true })
  const dialog = page.getByRole('dialog', { name: 'リンクの編集', exact: true })
  const search = dialog.getByRole('searchbox', { name: 'リンク先を検索', exact: true })
  const outline = dialog.getByRole('searchbox', { name: '文書内を検索', exact: true })
  const directInput = dialog.getByText('リンク先を直接入力', { exact: true })
  const scope = dialog.getByRole('combobox', { name: '検索範囲', exact: true })
  const method = dialog.getByRole('combobox', { name: '検索方式', exact: true })
  const match = dialog.getByRole('button', { name: money.title })

  async function openPicker() {
    await button(toolbar, '内部リンク').click()
    await expect(search).toBeVisible()
  }

  async function startParagraph() {
    await selectText(paragraphs.first(), true)
    await page.keyboard.press('Enter')
    await expect(paragraphs.nth(1)).toBeEmpty()
  }

  await sourceRow.dblclick()
  await expect(source).toHaveAttribute('aria-busy', 'false')
  await edit(page, '基本')

  await test.step('標準検索から文書全体へのリンクをクリックで挿入する', async () => {
    await startParagraph()
    await openPicker()
    await expect(method.locator('option:checked')).toHaveText('標準検索')
    await expect(directInput).toBeVisible()
    await search.fill(query)
    await match.click()
    await expect(search).toBeHidden()
    await expect(directInput).toBeHidden()
    await expect(outline).toBeVisible()
    await button(dialog, '文書全体').click()
    await expect(dialog).toBeHidden()
    await expect(linkToMoney(body, documentHref)).toBeVisible()
  })

  await test.step('検索条件を絞り、文書内から戻った後にキーボードで見出しを選ぶ', async () => {
    await startParagraph()
    await openPicker()
    await scope.selectOption({ label: '現在のBook' })
    await method.selectOption({ label: '部分一致' })
    const [bookKind, pageKind, tagKind] = ['Book', 'Page', 'Tag']
      .map(name => dialog.getByRole('checkbox', { name, exact: true }))
    await bookKind.check()
    await pageKind.check()
    await tagKind.uncheck()
    await search.fill(query)
    await expect(match).toBeVisible()
    await pageKind.uncheck()
    await expect(dialog.getByText('一致する文書はありません。', { exact: true })).toBeVisible()
    await expect(match).toHaveCount(0)
    await pageKind.check()
    await match.press('Enter')
    await expect(outline).toBeVisible()
    await button(dialog, 'リンク先の検索に戻る').click()
    await expect(search).toHaveValue(query)
    await expect(scope.locator('option:checked')).toHaveText('現在のBook')
    await expect(method.locator('option:checked')).toHaveText('部分一致')
    await expect(pageKind).toBeChecked()
    await expect(tagKind).not.toBeChecked()
    await match.click()

    const section = dialog.getByRole('treeitem', { name: heading })
    await expect(section).toBeVisible()
    await outline.fill('見出しにない検索語')
    await expect(section).toHaveCount(0)
    await outline.fill('仕組み')
    await expect(section).toBeVisible()
    for (const key of ['ArrowDown', 'Enter']) {
      await outline.dispatchEvent('keydown', { key, isComposing: true })
      await expect(outline).toBeFocused()
    }
    await outline.press('ArrowDown')
    await expect(section).toBeFocused()
    await page.keyboard.press('Enter')
    await expect(dialog).toBeHidden()
    await expect(linkToMoney(body, headingHref)).toBeVisible()
  })

  await test.step('文字選択を保って適用し、閉じる操作とリンク解除を確認する', async () => {
    await startParagraph()
    await page.keyboard.insertText(selectedText)
    const paragraph = paragraphs.nth(1)
    await selectText(paragraph)
    await expect.poll(() => page.evaluate(() => getSelection()?.toString())).toBe(selectedText)
    await openPicker()
    await search.fill(query)
    await match.click()
    await button(dialog, '閉じる').click()
    await expect(dialog).toBeHidden()
    await expect(paragraph).toHaveText(selectedText)
    await expect(paragraph.getByRole('link')).toHaveCount(0)

    await selectText(paragraph)
    await openPicker()
    await search.press('Escape')
    await expect(dialog).toBeHidden()
    await expect(paragraph.getByRole('link')).toHaveCount(0)

    await selectText(paragraph)
    await openPicker()
    await search.fill(query)
    await match.click()
    await button(dialog, '文書全体').click()
    await expect(dialog).toBeHidden()
    await expect(paragraph.getByRole('link', { name: selectedText, exact: true })).toHaveAttribute('href', documentHref)
    await selectText(paragraph)
    await openPicker()
    await button(dialog, 'リンクを解除').click()
    await expect(dialog).toBeHidden()
    await expect(paragraph).toHaveText(selectedText)
    await expect(paragraph.getByRole('link')).toHaveCount(0)
  })

  await test.step('保存と再読み込みの後、リンクをクリックして文書先頭と見出しを開く', async () => {
    const [saved] = await Promise.all([
      page.waitForResponse(response => new URL(response.url()).pathname === editPath(life.key)
        && response.request().method() === 'POST'),
      button(editor, '保存').click(),
    ])
    expect(saved.status()).toBe(200)
    await expect(button(editor, '保存')).toBeDisabled()
    await button(editor, '閲覧に戻る').click()
    await page.reload()
    await expect(source).toHaveAttribute('aria-busy', 'false')
    await expect(source.getByRole('link', { name: money.title, exact: true })).toHaveCount(2)
    await expect(source.getByText(selectedText, { exact: true })).toBeVisible()
    await expect(source.getByRole('link', { name: selectedText, exact: true })).toHaveCount(0)

    await linkToMoney(source, documentHref).click()
    await expect(target).toHaveAttribute('aria-busy', 'false')
    await expect(target.getByRole('heading', { name: money.title, level: 1, exact: true })).toBeInViewport()
    await expect.poll(() => target.evaluate(element => element.closest('.reader-main')!.scrollTop)).toBe(0)

    await sourceRow.dblclick()
    await expect(source).toHaveAttribute('aria-busy', 'false')
    await linkToMoney(source, headingHref).click()
    const destination = target.locator(`[data-anchor="${money.anchor}"]`).getByRole('heading', { name: heading, exact: true })
    await expect(destination).toBeInViewport()
    await expect.poll(() => destination.evaluate(element => {
      const pane = element.closest('.reader-main')!
      return Math.abs(element.getBoundingClientRect().top - pane.getBoundingClientRect().top)
    })).toBeLessThan(32)
  })
})
