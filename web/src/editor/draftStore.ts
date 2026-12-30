import { storageName } from '../publicPath.ts'

export interface DraftCandidate<T> {
  candidateId: string
  sessionId: string
  value: T
  updatedAt: number
  /** 同じブラウザタブで作った下書き。 */
  local: boolean
}

export interface DraftStore {
  read<T>(sessionId: string): Promise<T | null>
  write<T>(sessionId: string, targetKey: string, value: T): Promise<void>
  remove(sessionId: string): Promise<void>
  candidates<T>(targetKey: string): Promise<DraftCandidate<T>[]>
}

interface DraftRecord<T> {
  owner: string
  browserTab: string
  sessionId: string
  targetKey: string
  updatedAt: number
  value: T
}

let connection: Promise<IDBDatabase> | undefined
let browserTab: string | undefined
const localGenerations = new Map<string, number>()

function database(): Promise<IDBDatabase> {
  if (connection) return connection
  const opening = new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open(storageName('sousarc.editor.drafts'), 1)
    request.onupgradeneeded = () => {
      const db = request.result
      db.createObjectStore('accounts')
      const drafts = db.createObjectStore('drafts', { keyPath: ['owner', 'browserTab', 'sessionId'] })
      drafts.createIndex('target', ['owner', 'targetKey'])
    }
    request.onerror = () => reject(new Error('下書きの読み書きに失敗しました。'))
    request.onsuccess = () => {
      const db = request.result
      function disconnected() {
        if (connection === opening) connection = undefined
      }
      db.onversionchange = () => { db.close(); disconnected() }
      db.onclose = disconnected
      resolve(db)
    }
  })
  connection = opening
  void opening.catch(() => { if (connection === opening) connection = undefined })
  return opening
}

function tabIdentity(): string {
  if (browserTab) return browserTab
  const key = storageName('sousarc.editor.browser-tab')
  const navigation = performance.getEntriesByType('navigation')[0] as PerformanceNavigationTiming | undefined
  try {
    // 新しいタブに複製された sessionStorage と、既存タブの再読込を区別する。
    const restored = navigation?.type === 'navigate' ? null : sessionStorage.getItem(key)
    browserTab = restored || crypto.randomUUID()
    sessionStorage.setItem(key, browserTab)
  } catch {
    // セッション領域が無効でも、後から IndexedDB の復元候補を選べる。
    browserTab ??= crypto.randomUUID()
  }
  return browserTab
}

function result<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(new Error('下書きの読み書きに失敗しました。'))
  })
}

type Work<T> = (accounts: IDBObjectStore, drafts: IDBObjectStore) => Promise<T>

async function transaction<T>(db: IDBDatabase, mode: IDBTransactionMode, work: Work<T>): Promise<T> {
  const tx = db.transaction(['accounts', 'drafts'], mode)
  const committed = new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve()
    tx.onabort = () => reject(new DOMException('下書きの処理を中断しました。', 'AbortError'))
  })
  try {
    const [value] = await Promise.all([work(tx.objectStore('accounts'), tx.objectStore('drafts')), committed])
    return value
  } catch (error) {
    try { tx.abort() } catch { /* すでに終了したトランザクション。 */ }
    await committed.catch(() => {})
    throw error
  }
}

function expired(): Error {
  return new Error('この利用者の下書きセッションは終了しました。')
}

function invalidateLocal(owner: string) {
  localGenerations.set(owner, (localGenerations.get(owner) ?? 0) + 1)
  window.dispatchEvent(new CustomEvent('sousarc-drafts-cleared', { detail: owner }))
}

function deleteOwner(accounts: IDBObjectStore, drafts: IDBObjectStore, owner: string) {
  // 複合キーの2要素目は文字列。配列キーは全ての文字列キーより後に並ぶ。
  drafts.delete(IDBKeyRange.bound([owner], [owner, []]))
  accounts.delete(['generation', owner])
}

/** サーバーで確認した利用者と照合する。新しいログインでは直前の認証セッションの下書きを消去する。 */
export async function setAuthenticatedDraftOwner(owner: string | null, freshLogin = false): Promise<void> {
  const db = await database()
  await transaction(db, 'readwrite', async (accounts, drafts) => {
    const previous = await result<string | null | undefined>(accounts.get('active'))
    if (previous === owner && !freshLogin) return
    if (previous) {
      invalidateLocal(previous)
      deleteOwner(accounts, drafts, previous)
    }
    if (freshLogin && owner && previous !== owner) {
      invalidateLocal(owner)
      deleteOwner(accounts, drafts, owner)
    }
    accounts.put(owner, 'active')
  })
}

export async function forgetOwnerDrafts(owner: string): Promise<void> {
  invalidateLocal(owner)
  const db = await database()
  await transaction(db, 'readwrite', async (accounts, drafts) => {
    const active = await result(accounts.get('active'))
    deleteOwner(accounts, drafts, owner)
    if (active === owner) accounts.put(null, 'active')
  })
}

export async function openDraftStore(owner: string): Promise<DraftStore> {
  const generation = localGenerations.get(owner)
  const browserTab = tabIdentity()
  const db = await database()
  const grantKey = ['generation', owner]
  const token = await transaction(db, 'readwrite', async accounts => {
    const active = await result(accounts.get('active'))
    if (localGenerations.get(owner) !== generation || (active !== undefined && active !== owner)) throw expired()
    const grant = await result<string | undefined>(accounts.get(grantKey))
    if (grant) return grant
    const fresh = crypto.randomUUID()
    accounts.put(fresh, grantKey)
    return fresh
  })

  // 所有者の世代照合と本文の操作を同じトランザクションに含める。
  // 同じセッションの書込・破棄は呼び出した順に確定する。
  function access<T>(mode: IDBTransactionMode, action: (drafts: IDBObjectStore) => Promise<T>) {
    return transaction(db, mode, async (accounts, drafts) => {
      if (localGenerations.get(owner) !== generation || await result(accounts.get(grantKey)) !== token) throw expired()
      return action(drafts)
    })
  }
  return {
    read<T>(sessionId: string) {
      return access('readonly', async drafts => {
        const row = await result<DraftRecord<T> | undefined>(drafts.get([owner, browserTab, sessionId]))
        return row?.value ?? null
      })
    },
    write<T>(sessionId: string, targetKey: string, value: T) {
      return access('readwrite', async drafts => {
        await result(drafts.put({ owner, browserTab, sessionId, targetKey, updatedAt: Date.now(), value }))
      })
    },
    remove(sessionId: string) {
      return access('readwrite', async drafts => {
        await result(drafts.delete([owner, browserTab, sessionId]))
      })
    },
    candidates<T>(targetKey: string) {
      return access('readonly', async drafts => {
        const rows = await result<DraftRecord<T>[]>(drafts.index('target').getAll([owner, targetKey]))
        return rows.map(row => ({
          candidateId: JSON.stringify([row.browserTab, row.sessionId]), sessionId: row.sessionId,
          value: row.value, updatedAt: row.updatedAt, local: row.browserTab === browserTab,
        })).sort((a, b) => Number(b.local) - Number(a.local) || b.updatedAt - a.updatedAt)
      })
    },
  }
}
