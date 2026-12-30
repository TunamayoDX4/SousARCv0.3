import { AuthError, AuthInputError, ConnectionError } from './api.ts'
import { apiMessages, upstreamMessages } from './reasons.ts'

function unavailableMessage(error: AuthError) {
  const summary = `認証サービスを利用できません（HTTP ${error.status}）。\n`
  if (!error.hasErrorCode) return summary + '認証 API のエラー応答が想定した形式と異なります。\n管理者は中継先とサーバーの応答を確認してください。'
  if (error.status === 502) {
    const reason = error.upstreamError
    return summary + (reason && Object.hasOwn(upstreamMessages, reason)
      ? upstreamMessages[reason]
      : 'コンテンツサーバーから原典サーバーへの中継に失敗しました。\n管理者は接続先、稼働状況、相互 TLS 設定を確認してください。')
  }
  if (error.status === 503) return summary + '原典サーバーで認証処理を完了できませんでした。\n時間をおいて再試行し、解消しない場合は管理者に連絡してください。'
  return summary + '時間をおいて再試行し、解消しない場合は管理者に連絡してください。'
}

export function errorMessage(error: unknown) {
  if (error instanceof AuthInputError) return error.message
  if (error instanceof AuthError && error.code === 'unavailable') return unavailableMessage(error)
  if (error instanceof AuthError && Object.hasOwn(apiMessages, error.code)) return apiMessages[error.code]
  if (error instanceof ConnectionError) return '通信に失敗しました。接続を確認してもう一度お試しください。'
  return '認証操作を完了できませんでした。もう一度お試しください。'
}
