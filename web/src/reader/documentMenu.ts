import type { MenuItem } from './contextMenuTypes.ts'
import { readAnchor } from './documentLink.ts'
import type { Destination, DocumentAction } from './menuTabs.ts'
import type { TableDetails } from './tableDetails.ts'
import type { DocumentHeader, Entry, Tree, Workshop } from './types.ts'

export interface MenuTarget {
  area: 'tree' | 'document'
  headingAnchor?: string
  tableDetails?: TableDetails
  header?: DocumentHeader
  sourceId: number
  workshop: Workshop | null
  entry: Entry | null
  book: Entry | null
}
export type LibraryCreateKind = 'WorkShop' | 'Book' | 'Tag'
export type CreateKind = LibraryCreateKind | 'Page'
export type TransferRequest =
  | { kind: 'download'; entry: Entry }
  | { kind: 'upload'; workshop: Workshop; entry: Entry | null; sourceId: number }

export type ExportTarget = { workshop: Workshop; entry: Entry | null }

export interface MenuActions {
  batchExport?: (target: ExportTarget) => void
  transfer: (request: TransferRequest) => void
  permissions: Pick<DocumentHeader, 'can_create_child_page' | 'can_update_document'> | null
  navigate: (action: DocumentAction, destination: Destination) => void
  split: (edge: 'bottom' | 'right') => boolean
  create: (kind: CreateKind) => void
  link: (anchor?: string) => void
  tableDetails?: (details: TableDetails) => void
  clip: (mode: 'cut' | 'copy') => void
  paste?: { kind: Entry['kind']; run: () => void }
  remove: () => void
  trash: () => void
}

export function readerHeadingAnchor(element: Element): string | null {
  const heading = element.closest('.reader-main article .reader-content .reader-section > :is(h1, h2, h3, h4, h5, h6).reader-heading')
  return readAnchor('#' + (heading?.parentElement?.getAttribute('data-anchor') ?? ''))
}

export function readerTableDetails(element: Element): TableDetails | undefined {
  const table = element.closest<HTMLElement>('.reader-main article .reader-content .reader-table[data-table-header-position]')
  if (!table) return
  const { tableId, tableName, tableDescription, tableHeaderPosition } = table.dataset
  return { id: tableId ?? '', displayName: tableName ?? '', description: tableDescription ?? '',
    headerPosition: tableHeaderPosition === 'first_row' || tableHeaderPosition === 'first_column' ? tableHeaderPosition : 'none' }
}

export function owningBook(entry: Entry | null, tree?: Tree): Entry | null {
  if (!tree || !entry) return null
  const entries = new Map(tree.entries.map(row => [row.key, row]))
  let row: Entry | undefined = entry
  while (row && row.kind !== 'book') row = row.parent ? entries.get(row.parent) : undefined
  return row ?? null
}

const action = (id: string, label: string, run: () => void, disabled = false): MenuItem =>
  ({ kind: 'action', id: 'reader.' + id, label, run, disabled })
const submenu = (id: string, label: string, items: MenuItem[]): MenuItem =>
  ({ kind: 'submenu', id: 'reader.' + id, label, items })
const kinds = { book: 'Book', page: 'Page', tag: 'Tag' } as const

export function documentMenu(target: MenuTarget, a: MenuActions): MenuItem[] {
  const { area, entry, workshop } = target
  const owned = !!entry && entry.scope !== 'global'
  const editable = owned && a.permissions?.can_update_document === true
  const items: MenuItem[] = []
  function withTransfers() {
    const transfers: MenuItem[] = []
    if (entry) transfers.push(action('download', 'ダウンロード', () => a.transfer({ kind: 'download', entry })))
    if (workshop && a.batchExport) transfers.push(action('batch-export', 'Markdown 一括出力', () => a.batchExport?.({ workshop, entry })))
    if (workshop && entry?.kind !== 'tag') transfers.push(action('upload', 'アップロード', () =>
      a.transfer({ kind: 'upload', workshop, entry, sourceId: target.sourceId })))
    if (transfers.length) items.push({ kind: 'separator' }, ...transfers)
    return items
  }
  function destinations(label: string, command: DocumentAction, suffix: string) {
    const prefix = area === 'tree' ? '文書を' : ''
    return submenu(command + '.destinations', label, [
      action(command + '.tab', prefix + '現在のペイン' + suffix, () => a.navigate(command, 'tab')),
      action(command + '.bottom', prefix + '新しい水平分割ペイン' + suffix, () => a.navigate(command, 'bottom'), !a.split('bottom')),
      action(command + '.right', prefix + '新しい垂直分割ペイン' + suffix, () => a.navigate(command, 'right'), !a.split('right')),
    ])
  }
  if (area === 'document') {
    items.push(destinations('新しいタブに複製', 'duplicate', 'に複製'))
    if (editable) items.push(action('edit', '編集', () => a.navigate('edit', 'replace')), destinations('新しいタブで編集', 'edit', 'で編集'))
    items.push(action('link', 'リンクのコピー', a.link))
    const anchor = target.headingAnchor
    if (entry && anchor) items.push(action('heading-link', '見出しへのリンクをコピー', () => a.link(anchor)))
    const details = target.tableDetails
    if (details && a.tableDetails) items.push(action('table-details', '表の詳細', () => a.tableDetails?.(details)))
    return withTransfers()
  }
  if (entry) {
    items.push(action('open', '文書を開く', () => a.navigate('open', 'replace')), destinations('新しいタブで文書を開く', 'open', 'で開く'))
    if (editable) items.push(action('edit', '文書を編集', () => a.navigate('edit', 'replace')),
      destinations('新しいタブで文書を編集', 'edit', 'で編集'))
  }
  const create: MenuItem[] = []
  if (!entry) {
    create.push(action('create.workshop', '新規WorkShopの作成', () => a.create('WorkShop')))
    if (workshop) create.push(action('create.book', '新規Bookの作成', () => a.create('Book')))
  }
  if (workshop) create.push(action('create.tag', '新規Tagの作成', () => a.create('Tag')))
  if (entry && entry.kind !== 'tag' && a.permissions?.can_create_child_page === true) {
    create.push(action('create.page', '新規Pageの作成', () => a.create('Page')))
  }
  if (create.length) items.push(submenu('create', '新規文書の作成', create))

  const commands: MenuItem[] = []
  if (entry) {
    commands.push(action('link', 'リンクのコピー', a.link), action('copy', kinds[entry.kind] + 'のコピー', () => a.clip('copy')))
    if (owned) commands.push(action('cut', kinds[entry.kind] + 'の切取り', () => a.clip('cut')))
  }
  if (a.paste) commands.push(action('paste', kinds[a.paste.kind] + 'の貼付け', a.paste.run))
  if (owned) commands.push(action('remove', kinds[entry.kind] + 'の削除', a.remove))
  if (!entry && workshop) commands.push(action('trash', '削除済み文書', a.trash))
  if (commands.length) items.push({ kind: 'separator' }, ...commands)
  return withTransfers()
}
