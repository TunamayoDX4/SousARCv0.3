import { useLayoutEffect, useState } from 'react'

const labels = {
  profile: 'プロフィール設定',
  authentication: '認証設定',
  loginMethods: 'ログイン認証方式',
  integrations: '各種トークン・連携一覧',
  api: 'API設定',
  tokens: '発行済APIトークン一覧',
  permissions: 'トークンごとの権限',
  verifier: 'API検証',
}

export type SettingsTarget = keyof typeof labels
export type OptionsSelection = { target: SettingsTarget }
export type SettingsPage = 'profile' | 'authentication' | 'api'

export function pageFor(target: SettingsTarget): SettingsPage {
  if (target === 'profile') return 'profile'
  if (target === 'loginMethods' || target === 'integrations' || target === 'authentication') return 'authentication'
  return 'api'
}

export function headingId(id: string, target: SettingsTarget) {
  return id + '-' + target + '-heading'
}

export function scrollToHeading(destination: HTMLElement) {
  const body = destination.closest<HTMLElement>('.window-widget__body')
  if (!body) return
  const top = body.scrollTop + destination.getBoundingClientRect().top - body.getBoundingClientRect().top
    - parseFloat(getComputedStyle(body).paddingTop)
  body.scrollTo({
    top,
    behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth',
  })
}

export function SettingsHeading({ id, target, level }: { id: string; target: SettingsTarget; level: 3 | 4 | 5 }) {
  const Heading = level === 3 ? 'h3' : level === 4 ? 'h4' : 'h5'
  return <Heading id={headingId(id, target)} tabIndex={-1}>{labels[target]}</Heading>
}

export function SettingsNavigation({ id, selection, select, busy, verifier }: {
  id: string
  selection: OptionsSelection
  select: (target: SettingsTarget) => void
  busy: boolean
  verifier: boolean
}) {
  const [folded, setFolded] = useState<Partial<Record<SettingsTarget, boolean>>>({})
  const { target } = selection

  useLayoutEffect(() => {
    const page = pageFor(target)
    if (page !== target) {
      setFolded(previous => ({ ...previous, [page]: false, ...(target === 'permissions' && { tokens: false }) }))
    }
    const destination = document.getElementById(headingId(id, target))
    if (destination) {
      destination.focus({ preventScroll: true })
      scrollToHeading(destination)
    }
  }, [id, selection, target])

  function item(key: SettingsTarget, children?: SettingsTarget[]) {
    const group = id + '-' + key + '-children'
    const selected = key === target
    return <li key={key}>
      <div className="settings-nav-row">
        {children && <button type="button" className="settings-nav-toggle" disabled={busy}
          aria-expanded={!folded[key]} aria-controls={group}
          aria-label={labels[key] + (folded[key] ? 'を展開' : 'を折りたたむ')}
          onClick={() => setFolded(previous => ({ ...previous, [key]: !previous[key] }))}>
          <span aria-hidden="true">{folded[key] ? '▸' : '▾'}</span>
        </button>}
        <button type="button" disabled={busy} aria-pressed={selected} aria-controls={headingId(id, key)}
          onClick={() => select(key)}>{labels[key]}</button>
      </div>
      {children && <ul id={group} hidden={folded[key]}>
        {children.map(child => item(child, child === 'tokens' ? ['permissions'] : undefined))}
      </ul>}
    </li>
  }

  return <nav className="settings-navigation" aria-label="ユーザオプションのカテゴリ">
    <ul>
      {item('profile')}
      {item('authentication', ['loginMethods', 'integrations'])}
      {item('api', verifier ? ['tokens', 'verifier'] : ['tokens'])}
    </ul>
  </nav>
}
