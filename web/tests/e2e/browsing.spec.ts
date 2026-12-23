import { expect } from '@playwright/test'
import { randomUUID } from 'node:crypto'
import { setTimeout as delay } from 'node:timers/promises'
import { isDeepStrictEqual } from 'node:util'
import { book, life } from './editor-library.ts'
import { json, test } from './browsing-client.ts'

// The seeded Book (A) has life (B) then culture (D) in tree order. Childcare (C) is B's only child.
const childcare = { key: '01a1cdde-1b0b-785f-8e2f-24c05700a1e5', title: 'スプライトの子育て' }
const culture = { key: '01a1cdde-1b0b-7178-8bcc-2d8234bf97f2', title: 'スプライトの文化' }
const seconds = () => Math.floor(Date.now() / 1000)
const sessionPath = (code: string) => '/sessions/' + encodeURIComponent(code)
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i
type Position = {
  key: string; kind: string; title: string; handle: string
  snippet?: { type: string; text: string }; heading_id?: string; node_handle?: string
}
type Session = {
  session_code: string; revision: number; idle_seconds: number; expires_at: number
  current: Position | null; can_back: boolean; can_forward: boolean
}
type IndexItem = {
  heading_id: string; parent_id: string | null; level: number; depth: number
  title: string; node_handle: string; href: string
}
type Index = { items: IndexItem[]; total: number; next_cursor?: string }
type Section = { type: string; anchor: string; heading: { level: number; title: string }; children: unknown[] }
type Relations = { items: { handle: string; title: string; kind: string }[] }
type Search = { hits: { entry: { key: string }; document_handle: string }[]; incomplete: boolean }
type FailedTool = { result: { isError: boolean; content: { type: string; text: string }[] } }

function expectPosition(s: Session, doc: { key: string; title: string }, revision: number) {
  expect(s.revision).toBe(revision)
  expect(s.current?.key).toBe(doc.key)
  expect(s.current?.title).toBe(doc.title)
  expect(s.current?.kind).toBe(doc.key === book.key ? 'book' : 'page')
  expect(Boolean(s.current?.handle)).toBe(true)
}

function hasText(content: { type: string; text: string }[], fragment: string) {
  return content.some(item => item.type === 'text' && item.text.includes(fragment))
}

test.use({ trace: 'off', screenshot: 'off', video: 'off' })

test('索引の順序・見出しUUIDとリンクをRESTとMCPの両方で読める', async ({ browse }) => {
  const pat = await browse.issue('index-reader', { sessions: true })
  const { handle } = json<{ handle: string }>(await pat.rest('POST', '/handles', { key: life.key }))
  const doc = '/documents/' + encodeURIComponent(handle)
  const index = json<Index>(await pat.rest('GET', doc + '/index'))
  const titles = [life.title, '住まいと食べ物', '一日の流れ', '冬の過ごし方']
  expect(index.total).toBe(4)
  expect(index.items.map(h => h.title)).toEqual(titles)
  expect(index.items.map(h => h.level)).toEqual([1, 2, 2, 3])
  const [root, section, day, winter] = index.items
  expect(index.items.map(h => h.parent_id)).toEqual([null, root.heading_id, root.heading_id, day.heading_id])
  expect(section.depth).toBe(root.depth + 1)
  expect(day.depth).toBe(section.depth)
  expect(winter.depth).toBe(day.depth + 1)
  expect(new Set(index.items.map(h => h.heading_id)).size).toBe(4)
  for (const h of index.items) {
    expect(h.heading_id).toMatch(uuid)
    expect(h.node_handle).toMatch(/^[a-zA-Z0-9_-]{11}$/)
    expect(h.href).toBe('sarcdoc:' + life.key + '#' + h.node_handle)
  }
  const dual = await pat.tool<Index>('get_index', { handle })
  expect(isDeepStrictEqual(dual.structuredContent, index), 'same heading index over both protocols').toBe(true)
  expect(hasText(dual.content, section.href)).toBe(true)
  const filtered = json<Index>(await pat.rest('GET', doc + '/index?levels=2..3'))
  expect(filtered.items.map(h => h.heading_id)).toEqual([section.heading_id, day.heading_id])
  for (const [levels, expected] of [
    ['2', [section, day]], ['2..3', [section, day]], ['..=2', [root, section, day]], ['3..', [winter]], ['1..=3', index.items],
  ] as const) {
    const result = await pat.tool<Index>('get_index', { handle, levels })
    expect(result.structuredContent.items).toEqual(expected)
  }
  const invalid = json<FailedTool>(await pat.rpc('get_index', { handle, levels: '3..2' })).result
  expect(invalid.isError).toBe(true)
  expect(invalid.content[0].text).toContain('HTTP 400')
  for (const format of ['markdown', 'text']) {
    const response = await pat.rest('GET', doc + '/index?format=' + format)
    expect(response.status).toBe(200)
    expect(response.mediaType).toBe(format === 'markdown' ? 'text/markdown' : 'text/plain')
    expect(response.text.includes(section.title)).toBe(true)
  }

  const path = doc + '/section?heading_id=' + section.heading_id
  const ssdf = json<Section>(await pat.rest('GET', path))
  expect(ssdf.type).toBe('section')
  expect(ssdf.anchor).toBe(section.node_handle)
  expect(ssdf.heading).toEqual({ title: section.title, level: 2 })
  expect(ssdf.children.length).toBeGreaterThan(0)
  const explicit = await pat.tool<Section>('get_section', { handle, heading_id: section.heading_id, format: 'json' })
  expect(isDeepStrictEqual(explicit.structuredContent, ssdf), 'same SSDF section over both protocols').toBe(true)
  const s = json<Session>(await pat.rest('POST', '/sessions', {}), [201])
  const pathS = sessionPath(s.session_code)
  const current = json<Session>(await pat.rest('PATCH', pathS + '/cursor', {
    action: 'open', url: section.href, base_revision: 0,
  }))
  expectPosition(current, life, 1)
  expect(current.current?.heading_id).toBe(section.heading_id)
  expect(current.current?.node_handle).toBe(section.node_handle)
  const args = { session_code: s.session_code }
  const markdown = await pat.tool('get_section', { ...args, heading_id: section.heading_id })
  expect(hasText(markdown.content, '古木の洞')).toBe(true)
  expect(hasText(markdown.content, winter.title)).toBe(false)
  const mixed = await pat.tool<{ key: string; handle: string; heading_id: string; revision: string }>(
    'get_section', { ...args, format: 'json_markdown' },
  )
  expect(mixed.structuredContent).toMatchObject({ key: life.key, handle, heading_id: section.heading_id })
  expect(mixed.structuredContent.revision).toBeTruthy()
  expect(hasText(mixed.content, '古木の洞')).toBe(true)
  const currentIndex = json<Index>(await pat.rest('GET', pathS + '/current/index'))
  expect(isDeepStrictEqual(currentIndex, index), 'same index for the session and document handle').toBe(true)
  const exported = await pat.rest('GET', pathS + '/current/export')
  expect(exported.status).toBe(200)
  expect(exported.mediaType).toBe('text/markdown')
  expect(exported.text.includes(winter.title)).toBe(true)
  expect((await pat.tool<undefined>('get_document', args)).content).toEqual([{ type: 'text', text: exported.text }])
  const currentNode = await pat.tool<Section>('get_node', { ...args, node: section.node_handle, format: 'json' })
  expect(currentNode.structuredContent.anchor).toBe(section.node_handle)
  const read = json<Session>(await pat.rest('GET', pathS))
  expect(read.revision).toBe(1)
  expect(read.current?.heading_id).toBe(section.heading_id)
  const byId = (await pat.tool<Session>('move_cursor', {
    ...args, action: 'open', base_revision: 1, key: life.key, heading_id: winter.heading_id,
  })).structuredContent
  expectPosition(byId, life, 2)
  expect(byId.current?.node_handle).toBe(winter.node_handle)
  const child = json<Session>(await pat.rest('PATCH', pathS + '/cursor', { action: 'first_child', base_revision: 2 }))
  expectPosition(child, childcare, 3)
  expect(child.current?.heading_id).toBeUndefined()
  expect(child.current?.node_handle).toBeUndefined()
})

test('50見出しずつ索引を読み、改版後は古いカーソルを拒否する', async ({ browse }) => {
  const pat = await browse.issue('index-pages', { sessions: true, write: true })
  const parent = json<{ handle: string }>(await pat.rest('POST', '/handles', { key: book.key }))
  const anchor = (n: number) => Buffer.from([0, 0, 0, 0, 0, 0, 0, n]).toString('base64url')
  const titles = ['索引のページ送り', ...Array.from({ length: 50 }, (_, i) => i < 2 ? '同名の見出し' : '見出し ' + (i + 1))]
  const body = {
    schema_version: 10,
    'doc-root': {
      type: 'section', anchor: anchor(0), heading: { level: 1, title: titles[0] },
      children: titles.slice(1).map((title, i) => ({
        type: 'section', anchor: anchor(i + 1), heading: { level: 2, title }, children: [],
      })),
    },
  }
  const page = json<{ document_handle: string; revision: string }>(await pat.rest('POST', '/pages', {
    parent_handle: parent.handle, request_id: randomUUID(), title: '索引のページ送り', body,
  }))
  const path = '/documents/' + encodeURIComponent(page.document_handle)
  const index = path + '/index'
  const first = json<Index>(await pat.rest('GET', index))
  expect(first.total).toBe(51)
  expect(first.items.map(item => item.title)).toEqual(titles.slice(0, 50))
  const [firstName, secondName] = first.items.slice(1, 3)
  expect(firstName.heading_id).not.toBe(secondName.heading_id)
  for (const [occurrence, item] of [[1, firstName], [2, secondName]] as const) {
    const detail = await pat.tool<Section>('get_section', {
      handle: page.document_handle, heading: item.title, occurrence, format: 'json',
    })
    expect(detail.structuredContent.anchor).toBe(item.node_handle)
  }
  expect(Boolean(first.next_cursor)).toBe(true)
  const args = { handle: page.document_handle, cursor: first.next_cursor, format: 'json_markdown' }
  const last = await pat.tool<Index>('get_index', args)
  expect(last.structuredContent.items.map(item => item.title)).toEqual(titles.slice(50))
  expect(Boolean(last.structuredContent.next_cursor)).toBe(false)
  expect(hasText(last.content, last.structuredContent.items[0].href)).toBe(true)
  const renamed = '改版した見出し'
  body['doc-root'].children[0].heading.title = renamed
  expect((await pat.rest('PATCH', path, {
    request_id: randomUUID(), base_revision: page.revision, title: '改版した文書', body,
  })).status).toBe(200)
  expect((await pat.rest('GET', index + '?cursor=' + encodeURIComponent(first.next_cursor!))).status).toBe(409)
  const stale = json<FailedTool>(await pat.rpc('get_index', args)).result
  expect(stale.isError).toBe(true)
  expect(stale.content[0].text).toContain('HTTP 409 (stale_cursor)')
  const refreshed = json<Index>(await pat.rest('GET', index))
  expect(refreshed.items[1]).toEqual({ ...firstName, title: renamed })
  expect(refreshed.items.slice(2)).toEqual(first.items.slice(2))
})

test('同じPATの二つの現在地を独立に保ち、直属のPage・検索範囲・履歴を共有する', async ({ browse, library }) => {
  const pat = await browse.issue('navigation', { sessions: true })
  const first = json<Session>(await pat.rest('POST', '/sessions', {}), [201])
  const second = (await pat.tool<Session>('manage_session', { action: 'create' })).structuredContent
  for (const s of [first, second]) {
    expect(s.session_code).toMatch(/^navigation:[A-Za-z0-9_-]+$/)
    expect(s.current).toBeNull()
    expect(s.revision).toBe(0)
    expect(s.idle_seconds).toBe(86400)
    expect([s.can_back, s.can_forward]).toEqual([false, false])
  }
  expect(first.session_code).not.toBe(second.session_code)
  const args = { session_code: first.session_code }
  const path = sessionPath(first.session_code)
  const other = sessionPath(second.session_code)
  const sessionCodes = () => pat.rest('GET', '/sessions').then(r => json<{ sessions: Session[] }>(r).sessions.map(s => s.session_code).sort())
  expect(await sessionCodes()).toEqual([first.session_code, second.session_code].sort())
  const listing = await pat.tool<{ sessions: Session[] }>('manage_session', { action: 'list' })
  expect(listing.structuredContent.sessions.map(s => s.session_code).sort()).toEqual(await sessionCodes())
  const move = async (action: string, base_revision: number, locator = {}) =>
    json<Session>(await pat.rest('PATCH', path + '/cursor', { action, base_revision, ...locator }))
  const mcpMove = async (action: string, base_revision: number) =>
    (await pat.tool<Session>('move_cursor', { ...args, action, base_revision })).structuredContent

  expect((await pat.rest('GET', path + '/current')).status).toBe(409)
  const opened = await pat.tool<Session>('move_cursor', { ...args, action: 'open', base_revision: 0, key: book.key, format: 'json' })
  expectPosition(opened.structuredContent, book, 1)
  const currentBook = (await pat.tool<{ document: Position }>('get_handle', args)).structuredContent
  expect(currentBook.document).toMatchObject({ key: book.key, title: book.title, snippet: { text: expect.any(String) } })
  expect((await pat.tool<Index>('get_index', args)).structuredContent.items[0].title).toBe('スプライトの設定')
  const children = json<Relations>(await pat.rest('GET', path + '/current/relations?relation=children'))
  expect(children.items.map(item => [item.kind, item.title])).toEqual([['page', life.title], ['page', culture.title]])
  const mcpChildren = await pat.tool<Relations>('list_document_relations', { ...args, relation: 'children' })
  expect(mcpChildren.structuredContent).toEqual(children)
  for (const child of children.items) expect(hasText(mcpChildren.content, child.title)).toBe(true)
  const firstChild = await pat.tool<undefined>('move_cursor', { ...args, action: 'first_child', base_revision: 1, format: 'markdown' })
  expect(firstChild.structuredContent).toBeUndefined()
  expect(hasText(firstChild.content, life.title)).toBe(true)
  const b = json<Session>(await pat.rest('GET', path))
  expectPosition(b, life, 2)
  expect(b.current?.handle).toBe(children.items[0].handle)
  expect(Boolean(b.current?.snippet?.text)).toBe(true)
  const alt = json<Session>(await pat.rest('PATCH', other + '/cursor', {
    action: 'open', base_revision: 0, handle: children.items[1].handle,
  }))
  expectPosition(alt, culture, 1)
  const details = json<{ handle: string; document: Position }>(await pat.rest('GET', path + '/current'))
  expect(details.handle).toBe(b.current!.handle)
  expect(details.document.key).toBe(life.key)
  expect(Boolean(details.document.snippet?.text)).toBe(true)
  const handle = await pat.tool<typeof details>('get_handle', args)
  expect(handle.structuredContent.document.key).toBe(life.key)
  expect(hasText(handle.content, life.title)).toBe(true)

  const relation = (await pat.tool<Relations>('list_document_relations', { ...args, relation: 'children' })).structuredContent
  expect(relation.items.map(item => item.title)).toEqual([childcare.title])
  const query = { query: 'スプライト', fields: ['title'], kinds: ['page'], methods: { partial: 1 }, preprocess: 'identity' }
  const keys = (result: Search) => {
    expect(result.incomplete).toBe(false)
    expect(result.hits.every(hit => Boolean(hit.document_handle))).toBe(true)
    return result.hits.map(hit => hit.entry.key).sort()
  }
  const subtree = [life.key, childcare.key].sort()
  expect(keys(json<Search>(await pat.rest('QUERY', path + '/search', query)))).toEqual(subtree)
  expect(keys((await pat.tool<Search>('search', { ...args, ...query })).structuredContent)).toEqual(subtree)
  expect(keys((await pat.tool<Search>('search', { ...args, ...query, scope: 'subtree' })).structuredContent)).toEqual(subtree)
  expect(keys(json<Search>(await pat.rest('QUERY', path + '/search', { ...query, scope: 'document' })))).toEqual([life.key])
  expect(keys((await pat.tool<Search>('search', { ...args, ...query, scope: 'document' })).structuredContent)).toEqual([life.key])
  const global = (await pat.tool<Search>('search', { ...args, ...query, scope: 'global' })).structuredContent
  expect(keys(global)).toContain(culture.key)
  expect(keys(global)).toEqual(keys(json<Search>(await pat.rest('QUERY', '/search', query))))
  expectPosition(json<Session>(await pat.rest('GET', path)), life, 2)
  const c = await move('first_child', 2)
  expectPosition(c, childcare, 3)
  expect(c.current?.handle).toBe(relation.items[0].handle)
  expect((await pat.rest('PATCH', path + '/cursor', { action: 'parent', base_revision: 2 })).status).toBe(409)
  expect((await pat.rest('PATCH', path + '/cursor', { action: 'first_child', base_revision: 3 })).status).toBe(404)
  const parent = { ...args, action: 'parent', base_revision: 3 }
  const moves = await Promise.all([
    pat.rpc('move_cursor', parent), pat.rpc('move_cursor', parent),
  ])
  const replies = moves.map(reply => json<FailedTool>(reply).result)
  const rejected = replies.filter(reply => reply.isError)
  expect(rejected).toHaveLength(1)
  expect(rejected[0].content[0].text).toContain('HTTP 409 (stale_revision)')
  expectPosition(json<Session>(await pat.rest('GET', path)), life, 4)
  const back = await move('back', 4)
  expectPosition(back, childcare, 5)
  expect([back.can_back, back.can_forward]).toEqual([true, true])
  await library.restart()
  await library.restartContent()
  const statusArgs = { ...args, action: 'status' }
  expectPosition((await pat.tool<Session>('manage_session', statusArgs)).structuredContent, childcare, 5)
  expectPosition((await pat.tool<Session>('manage_session', { ...statusArgs, format: 'json' })).structuredContent, childcare, 5)
  for (const format of ['markdown', 'text']) {
    const state = await pat.tool<undefined>('manage_session', { ...statusArgs, format })
    expect(state.structuredContent).toBeUndefined()
    expect(hasText(state.content, childcare.title)).toBe(true)
  }
  const forward = await mcpMove('forward', 5)
  expectPosition(forward, life, 6)
  expect(forward.can_forward).toBe(false)
  const again = await mcpMove('back', 6)
  expectPosition(again, childcare, 7)
  expect(again.can_forward).toBe(true)
  const fromGlobal = await pat.tool<Session>('move_cursor', {
    ...args, action: 'open', base_revision: 7, handle: global.hits.find(hit => hit.entry.key === culture.key)!.document_handle,
  })
  expectPosition(fromGlobal.structuredContent, culture, 8)
  expect(fromGlobal.structuredContent.can_forward).toBe(false)
  const backToBook = await pat.tool<undefined>('move_cursor', { ...args, action: 'parent', base_revision: 8, format: 'text' })
  expect(backToBook.structuredContent).toBeUndefined()
  expect(hasText(backToBook.content, book.title)).toBe(true)
  expectPosition(json<Session>(await pat.rest('GET', path)), book, 9)
  expectPosition(json<Session>(await pat.rest('GET', other)), culture, 1)
  expect((await pat.tool<{ closed: boolean }>('manage_session', { ...args, action: 'close' })).structuredContent.closed).toBe(true)
  expect((await pat.rest('GET', path)).status).toBe(404)
  expect(await sessionCodes()).toEqual([second.session_code])
})

test('同名の別PAT・無効な権限・失効済みPATからのセッションアクセスを拒否する', async ({ browse }) => {
  const pat = await browse.issue('same.pat-01_~', { sessions: true })
  const second = await browse.issue('same.pat-01_~', { sessions: true })
  const disabled = await browse.issue('no-session', { sessions: false })
  const s = json<Session>(await pat.rest('POST', '/sessions', {}), [201])
  const path = sessionPath(s.session_code)
  expect(json<{ sessions: Session[] }>(await second.rest('GET', '/sessions')).sessions).toHaveLength(0)
  expect((await second.rest('GET', path)).status).toBe(404)
  expect((await second.rest('DELETE', path)).status).toBe(404)
  const statusArgs = { action: 'status', session_code: s.session_code }
  const denied = json<{ result: { isError?: boolean } }>(await second.rpc('manage_session', statusArgs))
  expect(denied.result.isError).toBe(true)
  expect((await disabled.rest('POST', '/sessions', {})).status).toBe(403)
  const disabledTool = json<{ result?: { isError?: boolean }; error?: { code: number } }>(
    await disabled.rpc('manage_session', { action: 'create' }),
  )
  expect(Boolean(disabledTool.result?.isError || disabledTool.error)).toBe(true)
  expect(json<Session>(await pat.rest('GET', path)).revision).toBe(0)
  expect((await pat.revoke()).status).toBe(204)
  expect((await pat.rest('GET', path)).status).toBe(401)
  expect((await pat.rpc('manage_session', statusArgs)).status).toBe(401)
  const own = json<Session>(await second.rest('POST', '/sessions', {}), [201])
  expect(own.session_code).not.toBe(s.session_code)
})

test('無操作期限の上限と秒単位の失効を適用し、一覧取得では期限を延長しない', async ({ browse }) => {
  const pat = await browse.issue('expiry', { sessions: true })
  const max = 604800
  for (const idle_seconds of [0, max + 1]) {
    expect((await pat.rest('POST', '/sessions', { idle_seconds })).status).toBe(400)
  }
  const before = seconds()
  const long = json<Session>(await pat.rest('POST', '/sessions', { idle_seconds: max }), [201])
  expect(long.idle_seconds).toBe(max)
  expect(long.expires_at).toBeGreaterThanOrEqual(before + max)
  expect(long.expires_at).toBeLessThanOrEqual(Math.min(seconds() + max, pat.expiresAt))
  const short = (await pat.tool<Session>('manage_session', { action: 'create', idle_seconds: 5 })).structuredContent
  expect(short.idle_seconds).toBe(5)
  const shortPath = sessionPath(short.session_code)
  const list = async () => json<{ sessions: Session[] }>(await pat.rest('GET', '/sessions')).sessions
  const waitUntil = (unixSeconds: number) => delay(Math.max(0, unixSeconds * 1000 + 100 - Date.now()))
  await waitUntil(short.expires_at - 3)
  const touched = json<Session>(await pat.rest('GET', shortPath))
  expect(touched.expires_at).toBeGreaterThan(short.expires_at)
  await waitUntil(touched.expires_at - 3)
  expect((await list()).find(s => s.session_code === short.session_code)?.expires_at).toBe(touched.expires_at)
  await waitUntil(touched.expires_at)
  expect((await pat.rest('GET', shortPath)).status).toBe(404)
  const expired = json<FailedTool>(await pat.rpc('manage_session', { action: 'status', session_code: short.session_code })).result
  expect(expired.isError).toBe(true)
  expect(expired.content[0].text).toContain('HTTP 404')
  expect((await list()).map(s => s.session_code)).toEqual([long.session_code])
})
