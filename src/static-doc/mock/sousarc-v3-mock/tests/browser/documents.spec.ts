import { expect, test } from '@playwright/test'
import { book, workshop, settings, life, culture, mockJson } from './helpers.ts'

test('opens all seven documents and renders basic elements in the viewer tab', async ({ page }) => {
  let errors = 0
  const bodyRequests: string[] = []
  page.on('pageerror', () => { errors++ })
  page.on('console', (message) => { if (message.type() === 'error') errors++ })
  page.on('response', (response) => { if (response.status() >= 400) errors++ })
  page.on('request', (request) => {
    if (request.resourceType() === 'fetch' && request.url().includes('/documents/')) bodyRequests.push(request.url())
  })
  await page.goto('/')
  const body = page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true })
  await expect(body.getByRole('heading', { level: 1 })).toHaveText('スプライトの設定')
  expect(bodyRequests.every((url) => url.includes('sprite-settings.json'))).toBe(true)
  await expect(body.locator('strong').first()).toHaveText('スプライト')
  await expect(body.locator('em')).toBeVisible()
  await expect(body.locator('code')).toHaveText('sprites-life')
  await expect(body.locator('ul ul')).toHaveCount(2)
  await expect(body.locator('ol')).toBeVisible()
  await expect(body.locator('blockquote')).toBeVisible()
  await expect(body.locator('table thead th')).toHaveCount(3)

  for (const title of ['スプライトの生態', 'スプライトの子育て', 'スプライトの文化', 'スプライトの教育', 'スプライトの技術', 'スプライトの通貨']) {
    const open = page.getByRole('button', { name: `${title}を開く`, exact: true })
    await open.click()
    await expect(body.getByRole('heading', { level: 1 })).toHaveText(title)
    await expect(open).toHaveAttribute('aria-current', 'page')
  }
  await page.getByRole('button', { name: 'スプライト設定を開く', exact: true }).click()
  await expect(body.getByRole('heading', { level: 1 })).toHaveText('スプライトの設定')
  await expect(page.getByRole('button', { name: '新しいタブ' })).toBeDisabled()
  await expect(page.locator('main').getByRole('tab')).toHaveCount(2)
  await expect(page.locator('.doc-count.book')).toHaveText('2/7(8)')
  expect(errors).toBe(0)
})

test('keyboard opening and tree disclosure remain independent and keep focus', async ({ page }) => {
  await page.goto('/')
  const open = page.getByRole('button', { name: 'スプライトの文化を開く', exact: true })
  await open.focus()
  await open.press('Enter')
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('スプライトの文化')
  await expect(open).toBeFocused()
  const collapse = page.getByRole('button', { name: 'スプライトの文化を折りたたむ', exact: true })
  await collapse.focus()
  await collapse.press('Space')
  await expect(page.getByRole('button', { name: 'スプライトの教育を開く', exact: true })).toHaveCount(0)
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('スプライトの文化')
  await expect(page.locator('.doc-count.book')).toHaveText('2/7(8)')
  const expand = page.getByRole('button', { name: 'スプライトの文化を展開する', exact: true })
  await expect(expand).toBeFocused()
  await expand.press('Enter')
  await expect(page.getByRole('button', { name: 'スプライトの教育を開く', exact: true })).toBeVisible()
})

test('a slow previous page cannot replace the latest selection', async ({ page }) => {
  const requested = Promise.withResolvers<void>()
  const release = Promise.withResolvers<void>()
  const completed = Promise.withResolvers<void>()
  await page.route('**/documents/sprites-life.json*', async (route) => {
    if (route.request().resourceType() !== 'fetch') return route.continue()
    requested.resolve()
    await release.promise
    try {
      await route.fulfill({ json: life })
    } finally {
      completed.resolve()
    }
  })
  await page.goto('/')
  await page.getByRole('button', { name: 'スプライトの生態を開く', exact: true }).click()
  await requested.promise
  await expect(page.locator('main').getByRole('status')).toHaveText('読み込み中…')
  await page.getByRole('button', { name: 'スプライトの文化を開く', exact: true }).click()
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('スプライトの文化')
  release.resolve()
  await completed.promise
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('スプライトの文化')
  await expect(page.locator('main').getByRole('alert')).toHaveCount(0)
})

test('failed body fetches show their source and can be retried', async ({ page }) => {
  let fail = true
  await page.route('**/documents/sprite-settings.json*', (route) => {
    if (route.request().resourceType() !== 'fetch') return route.continue()
    return fail ? route.fulfill({ status: 503 }) : route.fulfill({ json: settings })
  })
  await page.goto('/')
  await expect(page.locator('main').getByRole('alert')).toContainText('document')
  await expect(page.locator('main').getByRole('alert')).toContainText('HTTP 503')
  fail = false
  await page.getByRole('button', { name: '本文を再試行' }).click()
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('スプライトの設定')
})

test('reload keeps selection and collapsed branches while fetching changed body content', async ({ page }) => {
  let changed = false
  const updated = structuredClone(culture)
  updated['doc-root'].heading.title = '文化の更新された本文'
  await mockJson(page, 'documents/sprites-culture.json', () => changed ? updated : culture)
  await page.goto('/')
  const open = page.getByRole('button', { name: 'スプライトの文化を開く', exact: true })
  await open.click()
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('スプライトの文化')
  await page.getByRole('button', { name: 'スプライトの文化を折りたたむ', exact: true }).click()
  changed = true
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('文化の更新された本文')
  await expect(open).toHaveAttribute('aria-current', 'page')
  await expect(page.getByRole('button', { name: 'スプライトの文化を展開する', exact: true })).toBeVisible()
  await expect(page.getByRole('button', { name: 'スプライトの教育を開く', exact: true })).toHaveCount(0)
})

test('reload falls back to the book when the selected page is removed', async ({ page }) => {
  let removed = false
  const updated = structuredClone(book)
  updated.child_pages = [updated.child_pages[0]]
  await mockJson(page, 'books/sprite-ideas.json', () => removed ? updated : book)
  await page.goto('/')
  await page.getByRole('button', { name: 'スプライトの文化を開く', exact: true }).click()
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('スプライトの文化')
  removed = true
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('スプライトの設定')
  await expect(page.locator('.doc-count.book')).toHaveText('1/3(4)')
  await expect(page.getByRole('button', { name: 'スプライト設定を開く', exact: true })).toHaveAttribute('aria-current', 'page')
})

test('metadata without a body remains openable and an empty workshop has an empty state', async ({ page }) => {
  const legacy = structuredClone(book)
  delete legacy.body_path
  let empty = false
  await mockJson(page, 'workshop-info.json', () => empty ? { ...workshop, books: [] } : workshop)
  await mockJson(page, 'books/sprite-ideas.json', () => legacy)
  await page.goto('/')
  await expect(page.locator('main').getByRole('status')).toHaveText('本文はまだ登録されていません。')
  empty = true
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
  await expect(page.locator('main').getByRole('status')).toHaveText('表示する文書がありません。')
  await expect(page.locator('#doc-nav').getByRole('status')).toHaveText('文書はありません。')
})

test('literal markup is displayed as text and unsupported body nodes are reported', async ({ page }) => {
  let invalid = false
  const literal = structuredClone(settings)
  literal['doc-root'].children = [{ type: 'paragraph', children: [{ type: 'text', text: '<script>window.bad = true</script>' }] }]
  await page.route('**/documents/sprite-settings.json*', (route) => {
    if (route.request().resourceType() !== 'fetch') return route.continue()
    const body = structuredClone(literal)
    if (invalid) body['doc-root'].children = [{ type: 'unknown' }]
    return route.fulfill({ json: body })
  })
  await page.goto('/')
  const viewer = page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true })
  await expect(viewer.locator('p')).toHaveText('<script>window.bad = true</script>')
  await expect(viewer.locator('script')).toHaveCount(0)
  invalid = true
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
  await expect(page.locator('main').getByRole('alert')).toContainText('children[0].type')
  await expect(page.locator('main').getByRole('alert')).toContainText('対応していません')
  expect((await page.locator('main').getByRole('alert').innerText()).includes('unknown')).toBe(false)
})

test('document scrolling and wide tables stay inside the main pane without restyling the navigation', async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 640 })
  await page.goto('/')
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('スプライトの設定')
  const pane = page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true })
  await pane.evaluate((element) => { element.scrollTop = element.scrollHeight })
  expect(await pane.evaluate((element) => element.scrollTop)).toBeGreaterThan(0)
  await page.getByRole('button', { name: 'スプライトの技術を開く', exact: true }).click()
  await expect(page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true }).getByRole('heading', { level: 1 })).toHaveText('スプライトの技術')
  expect(await pane.evaluate((element) => element.scrollTop)).toBe(0)
  const table = page.locator('.doc-table-scroll')
  expect(await table.evaluate((element) => element.scrollWidth > element.clientWidth)).toBe(true)
  await table.focus()
  await table.press('ArrowRight')
  await expect.poll(() => table.evaluate((element) => element.scrollLeft)).toBeGreaterThan(0)
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  expect(await page.locator('.tree-table').evaluate((element) => getComputedStyle(element).borderCollapse)).toBe('separate')
  expect(await page.locator('.doc-content table').evaluate((element) => getComputedStyle(element).borderCollapse)).toBe('collapse')
  await expect(page.locator('#search-input')).toBeVisible()
  await expect(page.locator('#side-chat')).toHaveText('Chat')
  await expect(page.locator('main .tab-selector')).toBeInViewport()
  await expect(page.locator('#root > footer')).toBeInViewport()
})

test('reload rejects duplicate identities hidden in a collapsed branch and keeps the previous source', async ({ page }) => {
  let duplicate = false
  const invalid = structuredClone(book)
  invalid.child_pages[1].child_pages[2].page_uuid = invalid.child_pages[0].child_pages[0].page_uuid
  await mockJson(page, 'books/sprite-ideas.json', () => duplicate ? invalid : book)
  await page.goto('/')
  const open = page.getByRole('button', { name: 'スプライトの文化を開く', exact: true })
  await open.click()
  const viewer = page.getByRole('tabpanel', { name: 'Tab0 ビューア', exact: true })
  await expect(viewer.getByRole('heading', { level: 1 })).toHaveText('スプライトの文化')
  await page.getByRole('button', { name: 'スプライト設定を折りたたむ', exact: true }).click()
  await expect(open).toHaveCount(0)
  duplicate = true
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
  const error = page.locator('#doc-nav').getByRole('alert')
  await expect(error).toContainText('生成キー')
  await expect(error).toContainText('books[0].child_pages[1].child_pages[2]: page_uuid')
  await expect(error).toContainText('books[0].child_pages[0].child_pages[0]: page_uuid')
  const message = await error.innerText()
  expect(message.includes(invalid.child_pages[0].child_pages[0].page_uuid)).toBe(false)
  expect(message.includes('sprite-ideas.json')).toBe(false)
  await expect(viewer.getByRole('heading', { level: 1 })).toHaveText('スプライトの文化')
  duplicate = false
  await page.getByRole('button', { name: '文書を再読み込み', exact: true }).click()
  await expect(error).toHaveCount(0)
  await page.getByRole('button', { name: 'スプライト設定を展開する', exact: true }).click()
  await expect(open).toHaveAttribute('aria-current', 'page')
})
