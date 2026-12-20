import { AuthError, AuthInputError, ConnectionError } from './api.ts'

const apiMessages: Record<string, string> = {
  invalid_request: '入力内容を確認してください。',
  forbidden: '手続きを開始したブラウザで操作してください。必要な場合は手続きを初めからやり直してください。',
  unauthenticated: 'セッションの有効期限が切れました。ログインしてください。',
  invalid_proof: '認証を確認できませんでした。入力内容や認証器を確認してください。',
  invalid_flow: '手続きの期限が切れたか、使用済みです。続行できない場合は手続きを初めからやり直してください。',
  already_registered: 'この利用者 ID または認証器は登録済みです。',
  rate_limited: '試行回数の上限に達しました。時間をおいてお試しください。',
}

const upstreamMessages: Record<string, string> = {
  dns: '原典サーバーの名前を解決できません。\nコンテンツサーバーの DNS 設定と接続先のホスト名を確認してください。',
  refused: '原典サーバーへの接続が拒否されました。\n管理者は起動状態と待受ポートを確認してください。',
  timeout: '原典サーバーとの通信がタイムアウトしました。\n管理者は通信経路とサーバーの負荷を確認してください。',
  server_certificate: '原典サーバーの証明書を検証できません。\n管理者はホスト名、発行元の CA、有効期限を確認してください。',
  client_certificate: '原典サーバーがコンテンツサーバーの証明書を受け付けませんでした。\n管理者はクライアント証明書と発行元の CA を確認してください。',
  tls: 'サーバー間の TLS 通信に失敗しました。\n管理者は両サーバーの相互 TLS 設定を確認してください。',
  connect: 'コンテンツサーバーから原典サーバーに接続できません。\n管理者は接続先と通信経路を確認してください。',
  transport: '原典サーバーから応答を受け取れませんでした。\n管理者は両サーバーの稼働状況と通信経路を確認してください。',
}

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
