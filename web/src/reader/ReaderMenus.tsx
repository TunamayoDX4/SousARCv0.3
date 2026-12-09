import { useEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from 'react'
import { ContextMenu, contextMenuAnchor } from './ContextMenu'
import type { MenuAnchor } from './contextMenuTypes.ts'
import { documentUrl } from './documentAddress.ts'
import { documentMenu, type MenuTarget } from './documentMenu.ts'
import { LibraryDialog, libraryProblem, type LibraryWrite, type LibraryDialogRequest } from './LibraryDialog'
import { libraryCommand, type LibraryResult, type TransferTarget } from './libraryApi.ts'
import { readerRoutes, ReaderHttpError } from './api.ts'
import { readResource, useResource } from './useResource'
import type { Destination, DocumentAction } from './menuTabs.ts'
import type { Entry } from './types.ts'

type TriggerEvent = MouseEvent<HTMLElement> | KeyboardEvent<HTMLElement>
type Clipboard = { entry: Entry; mode: TransferTarget['mode'] }
export type MenuInvocation = { anchor: MenuAnchor; target: MenuTarget }

function nativeControl(target: EventTarget | null) {
  return target instanceof Element && !!target.closest('input, select, textarea, [contenteditable="true"], [role="textbox"]')
}

export function menuHandlers(invoke: (anchor: MenuAnchor, element: Element) => void,
  accepts: (element: Element) => boolean = () => true) {
  function trigger(target: EventTarget | null): target is Element {
    return target instanceof Element && !nativeControl(target) && accepts(target)
  }
  function open(event: TriggerEvent) {
    if (event.defaultPrevented || !trigger(event.target)) return
    const anchor = contextMenuAnchor(event)
    if (anchor) invoke(anchor, event.target)
  }
  return {
    onContextMenu: open, onKeyDown: open,
    onMouseDown: (event: MouseEvent<HTMLElement>) => {
      // Secondary mouse down otherwise focuses the reading surface before contextmenu fires.
      if (event.button === 2 && trigger(event.target)) event.preventDefault()
    },
  }
}

export function ReaderMenus({ menu, close, canSplit, navigate, openLink, applied, createPage }: {
  menu: MenuInvocation | null
  close: () => void
  canSplit: (id: number, edge: 'bottom' | 'right') => boolean
  navigate: (target: MenuTarget, action: DocumentAction, destination: Destination) => void
  openLink?: (sourceId: number, entry: Entry, anchor: string | null) => void
  createPage: (sourceId: number, parent: Entry, trigger: HTMLElement) => void
  applied: (command: LibraryWrite, receipt: LibraryResult, signal: AbortSignal, sourceId?: number) => Promise<void>
}) {
  const entry = menu?.target.entry
  const knownHeader = menu?.target.header
  const { result } = useResource('documentHeader', entry && !knownHeader ? readerRoutes.documentHeader(entry.key) : null)
  const info = knownHeader ?? (result.phase === 'ready' ? result.value : null)
  const [clip, setClip] = useState<Clipboard | null>(null)
  const [paste, setPaste] = useState<{ menu: MenuInvocation; clip: Clipboard; target: TransferTarget; revision: string }>()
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

  async function copyLink(entry: Entry) {
    copying.current?.abort()
    const controller = new AbortController()
    copying.current = controller
    try {
      const header = info ?? await readResource('documentHeader', readerRoutes.documentHeader(entry.key), controller.signal)
      const url = documentUrl(header.breadcrumbs.map(crumb => crumb.segment).join('/'), location.origin)
      try {
        await navigator.clipboard.writeText(url)
        if (!controller.signal.aborted) setNotice('リンクをコピーしました。')
      } catch {
        if (!controller.signal.aborted) setDialog({ kind: 'link', url })
      }
    } catch (err) {
      if (!controller.signal.aborted) setProblem(libraryProblem(err))
    }
  }

  function items({ target, anchor }: MenuInvocation) {
    const entry = target.entry
    return documentMenu(target, {
      permissions: info,
      navigate: (action, destination) => navigate(target, action, destination),
      split: edge => canSplit(target.sourceId, edge),
      create: type => {
        if (type === 'Page') {
          if (entry && info?.entry.key === entry.key && info.can_create_child_page) {
            createPage(target.sourceId, info.entry, anchor.trigger)
          }
        } else setDialog({ kind: 'create', type, target })
      },
      link: () => { if (entry) void copyLink(entry) },
      clip: mode => {
        if (!entry) return
        setClip({ entry, mode })
        setNotice('「' + entry.title + (mode === 'cut' ? '」を切取り対象にしました。' : '」をコピーしました。'))
      },
      paste: paste && paste.menu === menu && paste.clip === clip ? { kind: paste.clip.entry.kind, run: () => setDialog({
        kind: 'paste', command: { action: 'paste', request_id: crypto.randomUUID(), target: paste.target, revision: paste.revision },
      }) } : undefined,
      remove: () => { if (entry) setDialog({ kind: 'delete', key: entry.key, title: entry.title }) },
      trash: () => { if (target.workshop) setDialog({ kind: 'trash', workshop: target.workshop.key }) },
    })
  }

  return <>
    {menu && <ContextMenu anchor={menu.anchor} items={items(menu)} onClose={close} />}
    {notice && <div className="reader-library-notice" role="status">{notice}</div>}
    {problem && <div className="reader-library-notice" role="alert">{problem}</div>}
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
}
