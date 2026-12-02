export type MenuItem =
  | { kind: 'action'; label: string; run: () => void; disabled?: boolean; danger?: boolean }
  | { kind: 'submenu'; label: string; items: MenuItem[]; disabled?: boolean }
  | { kind: 'separator' }

export type MenuAnchor =
  | { x: number; y: number; trigger: HTMLElement }
  | { placement: 'bottom-end'; trigger: HTMLElement }
export type ContextMenuProps = { anchor: MenuAnchor; items: MenuItem[]; label?: string; onClose: () => void }
