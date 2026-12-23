import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from 'react'
import { ContextMenu, contextMenuAnchor } from './ContextMenu'
import type { MenuAnchor, MenuHit, MenuItem } from './contextMenuTypes.ts'
import { registerMenuLayer, resolveMenu } from './menuStack.ts'
import { documentMenu, readerHeadingAnchor, readerTableDetails, type ExportTarget, type MenuTarget, type TransferRequest } from './documentMenu.ts'
import { LibraryDialog, libraryProblem, type LibraryWrite, type LibraryDialogRequest } from './LibraryDialog'
import { libraryCommand, type LibraryResult, type TransferTarget } from './libraryApi.ts'
import { copyDocumentLink } from './linkService.ts'
import { readerRoutes, ReaderHttpError } from './api.ts'
import { readResource, useResource } from './useResource'
import type { Destination, DocumentAction } from './menuTabs.ts'
import type { Entry } from './types.ts'
import { TableDetailsWindow } from './TableDetailsWindow.tsx'
import type { TableDetails } from './tableDetails.ts'

type TriggerEvent = MouseEvent<HTMLElement> | KeyboardEvent<HTMLElement>
type Clipboard = { entry: Entry; mode: TransferTarget['mode'] }
type MenuInvocation = { anchor: MenuAnchor; target: MenuTarget; hit: MenuHit }

function menuHandlers(targetAt: (element: Element) => MenuTarget | null, items: (target: MenuTarget) => MenuItem[],
  menu: MenuInvocation | null, invoke: (menu: MenuInvocation) => void) {
  function targetFor(element: Element) {
    if (element.closest('input, select, textarea, [contenteditable]:not([contenteditable="false"]), [role="textbox"]')) return null
    const target = targetAt(element)
    if (target?.area !== 'document' || !target.entry) return target
    const headingAnchor = readerHeadingAnchor(element)
    const tableDetails = readerTableDetails(element)
    return { ...target, ...(headingAnchor && { headingAnchor }), ...(tableDetails && { tableDetails }) }
  }
  function open(event: TriggerEvent) {
    if (event.defaultPrevented || !(event.target instanceof Element)) return
    if ('key' in event && event.key !== 'ContextMenu' && event.key !== 'F10') return
    const target = targetFor(event.target)
    if (!target) return
    const anchor = contextMenuAnchor(event)
    if (!anchor || !('x' in anchor)) return
    invoke({ target, anchor, hit: { element: event.target, x: anchor.x, y: anchor.y, keyboard: 'key' in event } })
  }
  return {
    ref: (region: HTMLElement | null) => {
      if (!region) return
      // A pane may finish loading its header independently of the menu's request.
      if (menu?.target.area === 'document' && region.contains(menu.hit.element)) {
        const target = targetFor(menu.hit.element)
        if (target?.header && target.header !== menu.target.header && target.entry?.key === menu.target.entry?.key) {
          invoke({ ...menu, target })
        }
      }
      return registerMenuLayer(region, hit => {
        const target = targetFor(hit.element)
        return target ? [{ op: 'add', items: items(target) }] : []
      })
    },
    onContextMenu: open, onKeyDown: open,
    onClick: (event: MouseEvent<HTMLElement>) => {
      const trigger = event.target instanceof Element && event.target.closest<HTMLElement>('[data-reader-menu]')
      if (!trigger || !event.currentTarget.contains(trigger)) return
      const target = targetFor(trigger)
      if (!target) return
      const { right, bottom } = trigger.getBoundingClientRect()
      invoke({ target, anchor: { trigger, placement: 'bottom-end' },
        hit: { element: trigger, x: right, y: bottom, keyboard: !event.detail } })
    },
    onMouseDown: (event: MouseEvent<HTMLElement>) => {
      // Secondary mouse down otherwise focuses the reading surface before contextmenu fires.
      if (event.button === 2 && event.target instanceof Element && targetFor(event.target)) event.preventDefault()
    },
  }
}

export type MenuRegion = (targetAt: (element: Element) => MenuTarget | null) => ReturnType<typeof menuHandlers>

// Resolve after the region refs have installed this render's permissions and paste actions.
function ReaderMenu({ anchor, resolve, close }: { anchor: MenuAnchor; resolve: () => MenuItem[]; close: () => void }) {
  const [items, setItems] = useState<MenuItem[]>([])
  useLayoutEffect(() => {
    const next = resolve()
    if (next.length) setItems(next)
    else close()
  }, [resolve, close])
  return items.length ? <ContextMenu anchor={anchor} items={items} onClose={close} /> : null
}

export function useReaderMenus({ canSplit, navigate, openLink, applied, createPage, transfer, batchExport }: {
  batchExport?: (target: ExportTarget) => void
  transfer: (request: TransferRequest) => void
  canSplit: (id: number, edge: 'bottom' | 'right') => boolean
  navigate: (target: MenuTarget, action: DocumentAction, destination: Destination) => void
  openLink?: (sourceId: number, entry: Entry, anchor: string | null) => void
  createPage: (sourceId: number, parent: Entry, trigger: HTMLElement) => void
  applied: (command: LibraryWrite, receipt: LibraryResult, signal: AbortSignal, sourceId?: number) => Promise<void>
}) {
  const [menu, setMenu] = useState<MenuInvocation | null>(null)
  const entry = menu?.target.entry
  const knownHeader = menu?.target.header
  const { result } = useResource('documentHeader', entry && !knownHeader ? readerRoutes.documentHeader(entry.key) : null)
  const loaded = result.phase === 'ready' ? result.value : undefined
  const [clip, setClip] = useState<Clipboard | null>(null)
  const [paste, setPaste] = useState<{ menu: MenuInvocation; clip: Clipboard; target: TransferTarget; revision: string }>()
  const [tableDetails, setTableDetails] = useState<TableDetails | null>(null)
  const [dialog, setDialog] = useState<LibraryDialogRequest | null>(null)
  const [notice, setNotice] = useState('')
  const [problem, setProblem] = useState('')
  const copying = useRef<AbortController | null>(null)
  useEffect(() => {
    if (menu) {
      copying.current?.abort()
      setNotice('')
      setProblem('')
    }
  }, [menu])
  useEffect(() => () => copying.current?.abort(), [])
  useEffect(() => {
    if (!menu || !clip || menu.target.area !== 'tree' || !menu.target.workshop) return
    const controller = new AbortController()
    const target = { mode: clip.mode, source_key: clip.entry.key, workshop_key: menu.target.workshop.key,
      target_key: menu.target.entry?.key ?? null }
    void libraryCommand({ action: 'check_paste', target }, controller.signal).then(result => {
      if (!controller.signal.aborted && result.revision && result.count > 0) setPaste({ menu, clip, target, revision: result.revision })
    }, err => {
      if (controller.signal.aborted) return
      if (clip.mode === 'cut' && err instanceof ReaderHttpError && err.status === 409) {
        setNotice('移動先に同じIDの文書があります。元のIDを維持できないため貼り付けられません。')
      } else if (!(err instanceof ReaderHttpError) || ![400, 403, 404, 409, 422].includes(err.status)) {
        setProblem('貼付け先を確認できませんでした。')
      }
    })
    return () => controller.abort()
  }, [menu, clip])

  async function copyLink(entry: Entry, info?: MenuTarget['header'], anchor?: string) {
    copying.current?.abort()
    const controller = new AbortController()
    copying.current = controller
    setNotice('')
    setProblem('')
    try {
      const header = info ?? await readResource('documentHeader', readerRoutes.documentHeader(entry.key), controller.signal)
      if (controller.signal.aborted) return
      const { copied, url } = await copyDocumentLink(header.breadcrumbs, anchor)
      if (controller.signal.aborted) return
      if (copied) setNotice('リンクをコピーしました。')
      else setDialog({ kind: 'link', url })
    } catch (err) {
      if (!controller.signal.aborted) setProblem(libraryProblem(err))
    } finally {
      if (copying.current === controller) copying.current = null
    }
  }

  function items(target: MenuTarget) {
    const entry = target.entry
    const active = menu && menu.target.area === target.area && menu.target.sourceId === target.sourceId
      && menu.target.workshop?.key === target.workshop?.key && menu.target.entry?.key === entry?.key
    const info = target.header ?? (active && loaded?.entry.key === entry?.key ? loaded : undefined)
    return documentMenu(target, {
      transfer, batchExport,
      permissions: info ?? null,
      navigate: (action, destination) => navigate(target, action, destination),
      split: edge => canSplit(target.sourceId, edge),
      create: type => {
        if (type === 'Page') {
          if (active && entry && info?.entry.key === entry.key && info.can_create_child_page) {
            createPage(target.sourceId, info.entry, menu.anchor.trigger)
          }
        } else setDialog({ kind: 'create', type, target })
      },
      link: anchor => { if (entry) void copyLink(entry, info, anchor) },
      tableDetails: setTableDetails,
      clip: mode => {
        if (!entry) return
        setClip({ entry, mode })
        setNotice('「' + entry.title + (mode === 'cut' ? '」を切取り対象にしました。' : '」をコピーしました。'))
      },
      paste: active && paste && paste.menu === menu && paste.clip === clip ? { kind: paste.clip.entry.kind, run: () => setDialog({
        kind: 'paste', command: { action: 'paste', request_id: crypto.randomUUID(), target: paste.target, revision: paste.revision },
      }) } : undefined,
      remove: () => { if (entry) setDialog({ kind: 'delete', key: entry.key, title: entry.title }) },
      trash: () => { if (target.workshop) setDialog({ kind: 'trash', workshop: target.workshop.key }) },
    })
  }

  const region: MenuRegion = targetAt => menuHandlers(targetAt, items, menu, setMenu)
  const overlays = <>
    {menu && <ReaderMenu anchor={menu.anchor} resolve={() => resolveMenu(menu.hit)} close={() => setMenu(null)} />}
    {notice && <div className="reader-library-notice" role="status">{notice}</div>}
    {problem && <div className="reader-library-notice" role="alert">{problem}</div>}
    {tableDetails && <TableDetailsWindow details={tableDetails} close={() => setTableDetails(null)} />}
    {dialog && <LibraryDialog request={dialog} close={() => setDialog(null)}
      onOpenLink={dialog.kind === 'create' && openLink
        ? (linked, anchor) => openLink(dialog.target.sourceId, linked, anchor) : undefined}
      applied={async (command, result, signal) => {
        await applied(command, result, signal, dialog.kind === 'create' ? dialog.target.sourceId : undefined)
        if (signal.aborted) return
        if (command.action === 'paste' && command.target.mode === 'cut') setClip(null)
        const message = { create_workshop: 'WorkShopを作成しました。', create_book: 'Bookを作成しました。',
          create_tag: 'Tagを作成しました。', delete: '文書を削除しました。', restore: '文書を復元しました。', paste: '文書を貼り付けました。' }
        setNotice(message[command.action])
      }} />}
  </>
  return { region, overlays, copyLink, setNotice }
}
