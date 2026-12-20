import { authOptions } from './api.ts'
import { errorMessage } from './errors.ts'

export type OptionsState =
  | { value: Awaited<ReturnType<typeof authOptions>>; error: '' }
  | { value?: undefined; error: string }

export function createOptionsLoader(update: (state: OptionsState) => void) {
  let generation = 0
  let pending: AbortController | undefined

  function cancel() {
    generation++
    pending?.abort()
    pending = undefined
  }

  async function loadOptions() {
    cancel()
    const request = generation
    pending = new AbortController()
    update({ error: '' })
    let result: OptionsState
    try {
      result = { value: await authOptions(pending.signal), error: '' }
    } catch (error) {
      result = { error: errorMessage(error) }
    }
    // 中止より先に応答の処理が始まっていても、古い成功・失敗は反映しない。
    if (request !== generation) return
    pending = undefined
    update(result)
  }

  return { loadOptions, cancel }
}
