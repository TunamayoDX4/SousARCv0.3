import type { Page } from '@playwright/test'

export async function serveReaderFixture(page: Page) {
  await page.route('**/fixture.html', route => route.fulfill({ contentType: 'text/html',
    body: '<!doctype html><meta charset="utf-8"><div id="root"></div><script type="module" src="/tests/e2e/fixtures/reader-actions.tsx"></script>' }))
  // The fixture sends JSON. Keep the other exports used by the lazy editor, including rangeBasis.
  await page.route(url => url.pathname === '/src/wasm.ts' && !url.searchParams.has('original'), route => route.fulfill({
    contentType: 'text/javascript',
    body: `
      export * from '/src/wasm.ts?original'
      export async function decode(kind, bytes) { return JSON.parse(new TextDecoder().decode(bytes)) }
      export async function encodeWrite(kind, value) { return new TextEncoder().encode(JSON.stringify(value)) }
    `,
  }))
}
