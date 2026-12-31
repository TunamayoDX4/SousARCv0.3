import { rootDiagnostics } from '../src/browserDiagnostics.ts'
import { useEffect, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { type Entry, clearTab, initialize, newTab, report, testKey } from './lab.ts'

const names = {
  lock: <><rect x="5" y="10" width="14" height="11" rx="3" /><path d="M8 10V7a4 4 0 0 1 8 0v3M12 14v3"/></>,
  check: <path d="m5 12 4 4 10-10"/>,
  download: <path d="M12 3v12m-5-5 5 5 5-5M4 16v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/>,
  copy: <><rect x="8" y="8" width="13" height="13" rx="2"/><path d="M16 5V4a1 1 0 0 0-1-1H5a2 2 0 0 0-2 2v10a1 1 0 0 0 1 1h1"/></>,
  reset: <path d="M4 5v6h6m-6-1a8 8 0 1 1 1 7"/>,
  arrow: <path d="M4 12h16m-6-6 6 6-6 6"/>,
  lab: <><path d="M7 3h10M9 3v6l-6 9q-2 3 2 3h14q4 0 2-3l-6-9V3M6 14h12"/><circle cx="13" cy="17" r=".5"/></>,
}

function Icon({ name }: { name: keyof typeof names }) {
  return <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" fill="none"
    stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">{names[name]}</svg>
}

// Generic security key, drawn locally so the lab has no external requests.
function KeyArt() {
  return <svg aria-hidden="true" className="key-art" viewBox="0 0 195 138">
    <defs>
      <linearGradient id="casing" x1="0" x2=".8" y1="0" y2="1">
        <stop stopColor="#425971"/><stop offset="1" stopColor="#122039"/>
      </linearGradient>
      <linearGradient id="contact"><stop stopColor="#efaf45"/><stop offset=".5" stopColor="#ffe39b"/><stop offset="1" stopColor="#d49438"/></linearGradient>
      <linearGradient id="steel" x1="0" y1=".3" x2="1" y2=".7">
        <stop stopColor="#a6b9cc"/><stop offset=".55" stopColor="#eef3f9"/><stop offset="1" stopColor="#859bb7"/>
      </linearGradient>
    </defs>
    <g transform="rotate(-31 94 68)">
      <rect x="33" y="45" width="140" height="54" rx="25" fill="#7298a8" opacity=".19" transform="translate(-6 7)"/>
      <rect x="144" y="58" width="37" height="28" rx="7" fill="#7789a2"/>
      <rect x="141" y="53" width="40" height="29" rx="7" fill="url(#steel)" stroke="#849db4"/>
      <rect x="20" y="45" width="131" height="54" rx="25" fill="#0b182a"/>
      <rect x="20" y="39" width="131" height="54" rx="25" fill="url(#casing)" stroke="#526784"/>
      <rect x="31" y="56" width="17" height="20" rx="8" fill="#b7d9dd" stroke="#0c162b" strokeWidth="3"/>
      <circle cx="107" cy="66" r="20" fill="#0c162b"/>
      <circle cx="107" cy="66" r="15" stroke="url(#contact)" strokeWidth="5" fill="#263451"/>
      <circle cx="107" cy="66" r="8" fill="url(#contact)"/>
      <rect x="67" y="64" width="8" height="4" rx="2" fill="#4ad9b3"/>
    </g>
    <path d="M36 52q-4-10 6-16M28 54q-5-17 10-25M20 55Q13 33 34 22" stroke="#309c92" strokeWidth="3.5" fill="none" strokeLinecap="round"/>
  </svg>
}

const phaseNames = { environment: '環境', start: '開始', device: 'キー', wasm: 'WASM', finish: '検証', clear: '終了' }
const actionNames = { setup: '準備', register: '登録', login: 'ログイン', clear: 'リセット' }

function Log({ entries }: { entries: Entry[] }) {
  const [notice, setNotice] = useState('')
  const list = useRef<HTMLOListElement>(null)
  useEffect(() => {
    if (list.current) list.current.scrollTop = list.current.scrollHeight
    setNotice('')
  }, [entries])
  async function copy() {
    try {
      await navigator.clipboard.writeText(report(entries))
      setNotice('ログをコピーしました。')
    } catch { setNotice('コピーできません。JSON を保存してください。') }
  }
  function download() {
    const url = URL.createObjectURL(new Blob([report(entries)], { type: 'application/json' }))
    const link = document.createElement('a')
    link.href = url
    link.download = 'sousarc-fido2-' + new Date().toISOString().replace(/[:.]/g, '-') + '.json'
    link.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
    setNotice('ログの保存を開始しました。')
  }
  return <section className="log" aria-labelledby="log-title">
    <div className="log-head">
      <h2 id="log-title"><span aria-hidden="true">›_</span>検証ログ</h2>
      <div className="tools">
        <button type="button" onClick={copy} disabled={!entries.length}><Icon name="copy" />コピー</button>
        <button type="button" onClick={download} disabled={!entries.length}><Icon name="download" />JSON 保存</button>
      </div>
    </div>
    <ol className="timeline" ref={list} tabIndex={0} aria-label="処理の記録">
      {entries.map((entry, i) => <li className={entry.outcome} key={i}>
        <div className="meta">
          <time dateTime={entry.at}>{new Date(entry.at).toLocaleTimeString('ja-JP', { hour12: false })}</time>
          <b>{entry.attempt ? actionNames[entry.action] + ' / ' : ''}{phaseNames[entry.phase]}</b>
          <span>+{entry.elapsedMs} ms</span>
        </div>
        <p>{entry.message}</p>
        {entry.observation && <div className="fields">
          {Object.entries(entry.observation).map(([name, value]) => <code key={name}>{name}=<strong>{String(value)}</strong></code>)}
        </div>}
      </li>)}
    </ol>
    <p className="log-footer" role="status">{notice || '直近の100件を表示します。コピー・保存には工程、処理時間、結果、原因だけを含めます。'}</p>
  </section>
}

function Lab() {
  const [ready, setReady] = useState<boolean>()
  const [entries, setEntries] = useState<Entry[]>([])
  const [registered, setRegistered] = useState(false)
  const [verified, setVerified] = useState(false)
  const [busy, setBusy] = useState(false)
  const tab = useRef('')
  const attempt = useRef(0)
  const operation = useRef<AbortController | null>(null)
  const record = (event: Entry) => setEntries(old => [...old.slice(-99), event])
  useEffect(() => {
    let active = true
    void initialize(event => { if (active) record(event) }).then(ok => {
      if (active) {
        if (ok) tab.current = newTab()
        setReady(ok)
      }
    })
    return () => { active = false; operation.current?.abort() }
  }, [])

  async function run() {
    if (!ready || operation.current) return
    const controller = new AbortController()
    operation.current = controller
    setBusy(true)
    try {
      if (registered) setVerified(false)
      const ok = await testKey(tab.current, registered ? 'login' : 'register', ++attempt.current, controller.signal, record)
      if (ok && !controller.signal.aborted) {
        if (registered) setVerified(true)
        else setRegistered(true)
      }
    } finally {
      operation.current = null
      setBusy(false)
    }
  }
  async function reset() {
    if (busy || !tab.current) return
    setBusy(true)
    await clearTab(tab.current, ++attempt.current, record)
    tab.current = newTab()
    setVerified(false)
    setRegistered(false)
    setBusy(false)
  }

  const last = entries.at(-1)
  const error = last?.outcome === 'error' || last?.outcome === 'cancelled'
  const canCancel = busy && last?.outcome === 'waiting' && (last.phase === 'start' || last.phase === 'device')
  const prompt = busy
    ? last?.phase === 'device' ? 'ブラウザーの案内に従ってキーを操作してください。' : 'サーバーと通信しています。'
    : error ? last.message
      : verified ? '検証成功。同じキーでログインできました。'
        : registered ? '登録できました。同じキーでログインしてください。'
          : ready ? 'キーを接続し、ブラウザーで「セキュリティ キー」を選びます。' : 'ブラウザーの機能を確認しています。'
  return <>
    <header><div className="shell nav">
      <div className="brand"><span><Icon name="lab" /></span>SousARC</div>
      <span className="nav-caption">FIDO2 Lab</span>
      <span className="host">localhost</span>
    </div></header>
    <main className="shell">
      <div className="intro">
        <h1>セキュリティキーの事前検証</h1>
        <p>YubiKey などの外付けキーで登録とログインを試します。SousARC のアカウントには影響しません。</p>
      </div>
      <div className="workspace">
        <section className="panel" aria-label="キーの検証">
          <div className="hero">
            <KeyArt />
            <div><div className="label">WebAuthn</div><h2>FIDO2 セキュリティキー</h2>
              <p>ES256 / P-256 ・ 本人確認必須</p>
            </div>
          </div>
          <div className="steps">
            {[['キーを登録', registered], ['同じキーでログイン', verified]].map(([name, done], i) =>
              <div key={i} className={done ? 'complete' : i === Number(registered) ? 'active' : 'next'}>
                <span>{done ? <Icon name="check"/> : i + 1}</span>{name}
              </div>)}
          </div>
          <div className="controls">
            <p role="status" className={error ? 'error' : verified ? 'success' : ''}>{prompt}</p>
            {canCancel
              ? <button className="cancel" type="button" onClick={() => operation.current?.abort()}>操作を中止</button>
              : <button className="primary" type="button" onClick={run} disabled={busy || !ready}>
                {busy ? '処理中…' : verified ? 'もう一度ログイン' : registered ? 'ログインを試す' : 'キーを登録する'}
                {!busy && <Icon name="arrow"/>}
              </button>}
            <button className="reset" type="button" onClick={reset} disabled={busy || !ready || !attempt.current}>
              <Icon name="reset"/>最初からやり直す
            </button>
          </div>
        </section>
        <Log entries={entries} />
      </div>
      <aside><Icon name="lock" /><div>
        <strong>PIN は OS またはブラウザーの確認画面でのみ入力してください。</strong>
        <p>このタブの検証データは、操作がないまま15分たつと期限切れになります。ページを更新する前にログを保存してください。キー本体の登録情報は、この画面から削除できません。</p>
      </div></aside>
    </main>
  </>
}

createRoot(document.getElementById('root')!, rootDiagnostics).render(<Lab />)
