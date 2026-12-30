import assert from 'node:assert/strict'
import { test } from 'node:test'
import { retryListenConflict, startupFailure } from './e2e/harness.ts'
import { childOutput } from './childProcess.ts'

const inUse = '別のプロセスがアドレスまたはポートを使用中です'
const conflict = startupFailure('原因　' + inUse + '（OS エラー 98）')!

test('only the startup cause is classified and child failures discard all process data', () => {
  assert.equal(conflict.message, 'test.startup.port_in_use')
  for (const role of ['authority', 'content']) {
    const fixed = 'SousARC STARTUP_ADDR_IN_USE service=' + role
    assert.equal(startupFailure(fixed)?.message, conflict.message)
    assert.equal(startupFailure(fixed + ' private'), undefined)
    assert.equal(startupFailure('SousARC STARTUP_BIND service=' + role), undefined)
  }
  assert.equal(startupFailure('原因　' + inUse + ' private'), undefined)
  assert.throws(() => childOutput('fixture', process.execPath, [
    '-e', 'console.log(process.argv[1]); console.error(process.env.SECRET); process.exit(1)', 'private-argument',
  ], { env: { SECRET: 'private-environment' } }), error =>
    error instanceof Error && error.message === 'test.fixture.failure' && !JSON.stringify(error).includes('private'))
})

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
