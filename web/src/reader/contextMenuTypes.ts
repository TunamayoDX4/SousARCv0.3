export type MenuItem =
  | { kind: 'action'; label: string; run: () => void; disabled?: boolean }
  | { kind: 'submenu'; label: string; items: MenuItem[]; disabled?: boolean }
  | { kind: 'separator' }

export type MenuAnchor = { x: number; y: number; trigger: HTMLElement }
export type ContextMenuProps = { anchor: MenuAnchor; items: MenuItem[]; onClose: () => void }
