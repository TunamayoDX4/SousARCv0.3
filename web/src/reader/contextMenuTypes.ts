export type MenuItem =
  | { kind: 'action'; id?: string; label: string; run: () => void; disabled?: boolean; danger?: boolean }
  | { kind: 'submenu'; id?: string; label: string; items: MenuItem[]; disabled?: boolean }
  | { kind: 'separator' }

export type MenuAnchor =
  | { x: number; y: number; trigger: HTMLElement }
  | { placement: 'bottom-end'; trigger: HTMLElement }
export type ContextMenuProps = { anchor: MenuAnchor; items: MenuItem[]; label?: string; onClose: () => void }

export type MenuOperation =
  | { op: 'reset' }
  | { op: 'add'; items: MenuItem[] }
  | { op: 'remove'; ids: string[] }

export type MenuHit = { element: Element; x: number; y: number; keyboard: boolean }
export type MenuLayer = (hit: MenuHit) => MenuOperation[]
export type MenuSnapshot = { items: SnapshotItem[] }
type SnapshotItem =
  | { kind: 'action'; id: string; label: string; disabled: boolean; danger: boolean }
  | { kind: 'submenu'; id: string; label: string; disabled: boolean; items: SnapshotItem[] }
  | { kind: 'separator' }
