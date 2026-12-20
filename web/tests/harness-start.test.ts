import assert from 'node:assert/strict'
import { test } from 'node:test'
import { retryListenConflict } from './e2e/harness.ts'

const inUse = '別のプロセスがアドレスまたはポートを使用中です'
const conflict = new Error('起動確認に失敗 sousarc-content-server の起動に失敗しました。\n原因　' + inUse + '（OS エラー 98）')

test('the harness retries initial port collisions and returns the successful deployment', async () => {
  let attempts = 0
  const result = await retryListenConflict(async () => {
    if (++attempts === 1) throw conflict
    return 'ready'
  })
  assert.equal(attempts, 2)
  assert.equal(result, 'ready')
})

test('a persistent collision stops after three launches and other failures are never retried', async () => {
  for (const error of [conflict, new Error('起動確認に失敗 証明書が無効です'), new Error(inUse)]) {
    let attempts = 0
    await assert.rejects(retryListenConflict(async () => {
      attempts++
      throw error
    }), reason => reason === error)
    assert.equal(attempts, error === conflict ? 3 : 1)
  }
})
