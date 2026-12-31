import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { chromium, expect, firefox, webkit, type Locator } from '@playwright/test'
import { createServer } from 'vite'
import { imageDeletedEvent } from '../src/images/types.ts'
import type { EditableBody, InlineNode } from '../src/reader/types.ts'

const smallKey = '019b2a41-72c4-7000-8000-123456789abc'
const largeKey = '019b2a41-72c4-7000-8000-123456789abd'
const missingKey = '019b2a41-72c4-7000-8000-123456789abe'
const small = { type: 'inline_image', image_key: smallKey, alt: '原寸',
  element_description: '行内では非表示の説明', viewer_enabled: true } as const
const images: Extract<InlineNode, { type: 'inline_image' }>[] = [
  small,
  { ...small, image_key: largeKey, alt: '幅不足', viewer_enabled: false },
  { ...small, image_key: largeKey, alt: 'サムネイル', thumbnail: { width: '200px', height: '60px' } },
  { ...small, image_key: missingKey, alt: '原本なし' },
]
let nextKey = 1
function key() {
  return (++nextKey).toString().padStart(10, 'A') + 'A'
}
const body: EditableBody = {
  schema_version: 9,
  'doc-root': { type: 'section', anchor: 'AAAAAAAAAAA', heading: { level: 1, title: '本文' }, children: [
    ...images.map(image => ({ type: 'paragraph' as const, key: key(), children: [
      { type: 'text' as const, key: key(), text: '前' }, { ...image, key: key() }, { type: 'text' as const, key: key(), text: '後' },
    ] })),
    { type: 'paragraph', key: key(), children: [{ ...images[1], key: key(), alt: '画像だけ', viewer_enabled: true }] },
    { type: 'table', header: { metadata: { key: 'AAAAAAAAAAE' }, settings: {} }, body: { rows: [{
      type: 'table_row', key: key(), cols: [{ type: 'table_cell', key: key(), children: [{ ...small, key: key() }] }, { type: 'table_cell', key: key(), children: [] }],
    }] } },
  ] },
}

async function assertBaseline(image: Locator) {
  // A zero-height inline block has its bottom edge on the surrounding text's baseline.
  const difference = await image.evaluate(img => {
    const container = img.closest('.reader-inline-image, .editor-inline-image')!
    const marker = document.createElement('span')
    marker.style.cssText = 'display:inline-block;width:0;height:0;vertical-align:baseline'
    container.before(marker)
    const difference = img.getBoundingClientRect().bottom - marker.getBoundingClientRect().bottom
    marker.remove()
    return difference
  })
  assert.ok(Math.abs(difference) < 1, `image bottom differs from the text baseline by ${difference}px`)
}

for (const engine of [chromium, firefox, webkit]) {
  test(`inline reader and editor image views in ${engine.name()}`, {
    skip: existsSync(engine.executablePath()) ? false : `${engine.name()} is not installed`,
  }, async t => {
    const module = 'inline-image-fixture'
    const server = await createServer({
      root: fileURLToPath(new URL('../', import.meta.url)), configFile: false, appType: 'custom', logLevel: 'silent',
      // Other test files serve different virtual entries from this project in parallel.
      cacheDir: 'node_modules/.vite-inline-image-view',
      server: { host: '127.0.0.1', port: 0, hmr: false },
      plugins: [{
        name: module,
        resolveId(id) { return id === module ? '\0' + module : undefined },
        load(id) {
          if (id !== '\0' + module) return
          return `
            import { createElement } from 'react'
            import { createRoot } from 'react-dom/client'
            import { bodyToDoc } from '/src/editor/adapter.ts'
            import { EditorState } from 'prosemirror-state'
            import { EditorView } from 'prosemirror-view'
            import { DocumentContent } from '/src/reader/DocumentContent.tsx'
            import { inlineImageView } from '/src/editor/imageBlock.ts'
            import '/src/reader/document.css'
            import '/src/editor/imageBlock.css'
            import '/src/editor/richtext.css'
            import 'prosemirror-view/style/prosemirror.css'
            const root = createRoot(document.querySelector('#reader'))
            const body = ${JSON.stringify(body)}
            const renderReader = tabId => root.render(createElement(DocumentContent, { key: tabId, body, tabId }))
            renderReader(1)
            window.remountReader = () => renderReader(2)
            const doc = bodyToDoc(body)
            doc.check()
            let firstImage
            doc.descendants((node, pos) => {
              if (node.type.name === 'inline_image') firstImage ??= pos
            })
            const view = new EditorView(document.querySelector('#editor'), {
              state: EditorState.create({ doc }), nodeViews: { inline_image: inlineImageView },
              attributes: { class: 'reader-content richtext-body' },
            })
            window.updateEditorThumbnail = () => view.dispatch(view.state.tr.setNodeMarkup(firstImage, undefined, {
              ...view.state.doc.nodeAt(firstImage).attrs, thumbnail: { width: '24px' }, alt: '変更後の原寸',
            }))
          `
        },
        configureServer(vite) {
          vite.middlewares.use((request, response, next) => {
            if (request.url !== '/fixture') return next()
            response.setHeader('Content-Type', 'text/html; charset=utf-8')
            response.end(`<!doctype html><html lang="ja"><head><meta charset="utf-8">
              <style>main { width: 300px; } .reader-content { font-size: 16px; }</style></head>
              <body><main id="reader"></main><main id="editor"></main><script type="module" src="/@id/${module}"></script></body></html>`)
          })
        },
      }],
    })
    t.after(() => server.close())
    await server.listen()
    const browser = await engine.launch({ executablePath: engine.executablePath() })
    t.after(() => browser.close())
    const page = await browser.newPage({ viewport: { width: 1024, height: 768 } })
    let pageErrors = 0
    page.on('pageerror', () => { pageErrors++ })
    t.after(() => assert.equal(pageErrors, 0))
    await page.route('**/api/v1/images/*', route => {
      const url = route.request().url()
      if (url.endsWith(missingKey)) return route.fulfill({ status: 404 })
      const width = url.endsWith(smallKey) ? 48 : 1200
      return route.fulfill({ contentType: 'image/svg+xml', body: `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${width / 2}"/>` })
    })
    await page.goto(new URL('/fixture', server.resolvedUrls!.local[0]).href)
    const reader = page.locator('#reader')
    const editor = page.locator('#editor')
    await expect(reader.locator('td .reader-inline-image')).toHaveCount(1)
    await expect(reader.locator('td').last()).toBeEmpty()
    await expect(reader.locator('.reader-inline-image')).toHaveCount(6)
    await expect(editor.locator('.editor-inline-image')).toHaveCount(6)
    await expect(editor.locator('td .editor-inline-image')).toHaveCount(1)
    for (const scope of [reader, editor]) {
      await expect(scope.locator('figcaption')).toHaveCount(0)
      await expect(scope.getByText(small.element_description)).toHaveCount(0)
      const natural = scope.getByAltText('原寸').first()
      await expect(natural).toHaveCSS('width', '48px')
      await expect(natural).toHaveCSS('height', '24px')
      await assertBaseline(natural)
      const resized = scope.getByAltText('幅不足')
      await expect(resized).toHaveCSS('width', scope === reader ? '284px' : '268px')
      await expect(resized).toHaveCSS('height', scope === reader ? '142px' : '134px')
      const alone = scope.getByAltText('画像だけ')
      await expect(alone).toHaveCSS('width', scope === reader ? '284px' : '268px')
      assert.ok(await alone.evaluate(img => img.getBoundingClientRect().right <= img.closest('p')!.getBoundingClientRect().right + 1))
      const thumbnail = scope.getByAltText('サムネイル')
      await expect(thumbnail).toHaveCSS('width', '120px')
      await expect(thumbnail).toHaveCSS('height', '60px')
      await assertBaseline(thumbnail)
      await expect(scope.getByText('原本なし', { exact: true })).toBeVisible()
    }
    const trigger = reader.getByRole('button', { name: '画像ビューワを開く（原寸）' }).first()
    const dialog = page.getByRole('dialog', { name: '画像ビューワ' })
    await editor.locator('td').getByAltText('原寸').click()
    await expect(editor.locator('td .editor-inline-image.ProseMirror-selectednode')).toHaveCount(1)
    await editor.getByAltText('原寸').first().click()
    await expect(editor.locator('.editor-inline-image.ProseMirror-selectednode')).toHaveCount(1)
    await page.keyboard.press('ArrowRight')
    await expect(editor.locator('.editor-inline-image.ProseMirror-selectednode')).toHaveCount(0)
    await page.evaluate(() => (window as unknown as { updateEditorThumbnail(): void }).updateEditorThumbnail())
    await expect(editor.getByAltText('変更後の原寸')).toHaveCSS('width', '24px')
    await expect(editor.getByAltText('変更後の原寸')).toHaveCSS('height', '12px')
    await expect(reader.getByRole('button', { name: /幅不足|原本なし/ })).toHaveCount(0)
    await trigger.press('Space')
    await expect(dialog.getByText(small.element_description)).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(trigger).toBeFocused()
    await trigger.press('Enter')
    await expect(dialog).toBeVisible()
    await page.evaluate(({ name, detail }) => window.dispatchEvent(new CustomEvent(name, { detail })),
      { name: imageDeletedEvent, detail: smallKey })
    await expect(dialog).toHaveCount(0)
    await expect(reader.locator('.reader-image__fallback').filter({ hasText: '原寸' })).toHaveCount(2)
    await expect(editor.locator('.editor-image-fallback').filter({ hasText: '変更後の原寸' })).toBeVisible()
    await page.evaluate(() => (window as unknown as { remountReader(): void }).remountReader())
    await expect(reader.locator('.reader-image__fallback').filter({ hasText: '原寸' })).toHaveCount(2)
  })
}
