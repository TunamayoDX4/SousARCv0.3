// These are help strings for project settings, not a second source of
// validation rules. The real configuration types still decide what is valid.
const HINTS: &[(&[&str], &str)] = &[
  (
    &["authority", "content", "auth", "storage", "images"],
    "設定例に沿って、この名前のテーブルと必須項目を記述してください。",
  ),
  (
    &["authority.listen", "content.listen"],
    "IP アドレスとポートを文字列で指定してください。",
  ),
  (
    &[
      "authority.cert",
      "authority.key",
      "authority.client_ca",
      "content.cert",
      "content.key",
      "content.authority_ca",
      "content.client_cert",
      "content.client_key",
    ],
    "対応する PEM ファイルのパスを文字列で指定してください。相対パスは設定ファイルのディレクトリが基準です。",
  ),
  (
    &["content.public_url"],
    "公開先を HTTPS URL で指定してください。直下ではキーを省略できます。",
  ),
  (
    &["content.authority_url"],
    "権威サーバーの HTTPS オリジンを指定してください。",
  ),
  (
    &["content.ui_dir"],
    "ui_dir を削除してください。配備ルートの usr/share/sousarc/frontend を使います。",
  ),
  (
    &["content.handle_store"],
    "handle_store を削除してください。配備ルートの var/lib/sousarc/content/db を使います。",
  ),
  (
    &[
      "authority.search_dictionary",
      "content.search_dictionary",
    ],
    "usr/share/sousarc/dictionaries 内に展開した辞書のディレクトリ名を指定してください。",
  ),
  (
    &["authority.max_document_bytes"],
    "バイト数を正の整数で指定してください。例 max_document_bytes = 134217728。",
  ),
  (
    &["images.storages"],
    "画像ストレージの保存先名、kind と保存方式ごとの項目を設定例と照合してください。",
  ),
  (
    &["images.max_upload_bytes"],
    "バイト数を正の整数で指定してください。例 max_upload_bytes = 33554432。",
  ),
  (
    &["authority.max_relation_hops"],
    "1〜4294967295 の整数を指定してください。例 max_relation_hops = 8。",
  ),
  (
    &["authority.batch_export_enabled"],
    "文書の一括取得の有効・無効を真偽値で指定してください。例 batch_export_enabled = false。",
  ),
  (
    &["authority.session_idle_seconds"],
    "無操作期限を秒単位の正の整数で指定してください。例 session_idle_seconds = 86400。",
  ),
  (
    &["authority.session_max_idle_seconds"],
    "無操作期限の上限を秒単位の正の整数で指定してください。例 session_max_idle_seconds = 604800。",
  ),
  (
    &["storage.driver"],
    "driver = \"fjall\" または driver = \"postgresql\" を指定してください。",
  ),
  (
    &["storage.path"],
    "path を削除してください。配備ルートの var/lib/sousarc/authority/db を使います。",
  ),
  (
    &["storage.url_env"],
    "接続 URL を格納する環境変数の名前を指定してください。",
  ),
  (
    &["auth.public_path"],
    "配置パスを末尾のスラッシュなしで指定してください。直下ではキーを省略してください。",
  ),
  (
    &["auth.public_origin"],
    "ブラウザーからアクセスする HTTPS オリジンを指定してください。",
  ),
  (
    &["auth.rp_id"],
    "公開オリジンに対応する WebAuthn のホスト名を指定してください。",
  ),
  (
    &["auth.api_verifier", "auth.api_verifier.enabled"],
    "[auth.api_verifier] の enabled に \"http\" と \"mcp\" から選んだ配列を指定してください。",
  ),
  (
    &["auth.email_delivery_enabled"],
    "メール配送の有効・無効を真偽値で指定してください。例 email_delivery_enabled = false。",
  ),
  (
    &["auth.smtp_host"],
    "SMTP サーバーのホスト名を文字列で指定してください。",
  ),
  (
    &["auth.smtp_port"],
    "SMTP のポートを 1〜65535 の整数で指定してください。例 smtp_port = 587。",
  ),
  (
    &["auth.smtp_tls"],
    "TLS の有効・無効を真偽値で指定してください。例 smtp_tls = true。",
  ),
  (
    &["auth.mail_from"],
    "送信元メールアドレスを指定してください。",
  ),
  (
    &["auth.smtp_username_env", "auth.smtp_password_env"],
    "SMTP 認証に使うユーザー名とパスワードの環境変数名を組で指定してください。",
  ),
  (
    &["logging"],
    "大文字のログレベル、区画と容量上限、保持日数を設定例と照合してください。区画は 1〜1024 MiB、上限は運用が区画の4倍以上、監査が2倍以上で各 1048576 MiB 以下です。日数は 1〜3650 日、slow_db_ms は 1〜600000 です。Authority の audit_days は deleted_lookup_days と pre_delete_history_days の合計以上にしてください。",
  ),
  (
    &[
      "logging.level",
      "logging.db_level",
      "logging.connection_level",
    ],
    "ERROR、WARN、INFO、DEBUG、TRACE のいずれかを指定してください。",
  ),
  (
    &["logging.slow_db_ms"],
    "1〜600000 ミリ秒の整数を指定してください。",
  ),
  (
    &["logging.segment_mib"],
    "1〜1024 MiB の整数を指定してください。",
  ),
  (
    &["logging.operational_cap_mib", "logging.audit_cap_mib"],
    "運用は区画の4倍以上、監査は2倍以上で、各 1048576 MiB 以下の整数を指定してください。",
  ),
  (
    &["logging.rolling"],
    "ログの切替間隔を interval_seconds、運用ログの保持数を max_files に整数で指定してください。",
  ),
  (
    &["logging.rolling.interval_seconds"],
    "1〜4294967295 秒の整数を指定してください。既定の 86400 秒では UTC の日付変更時に切り替えます。",
  ),
  (
    &["logging.rolling.max_files"],
    "運用ログの種類ごとに 0〜4294967295 本を指定します。0 は本数制限なし。起動時に上限を超えていれば古い順に削除します。監査原本は期限まで保護します。",
  ),
  (
    &["logging.authority"],
    "Authority では鍵交代と照会期間の項目だけを指定してください。Content ではこの節を削除してください。",
  ),
  (
    &[
      "logging.application_days",
      "logging.db_days",
      "logging.connection_days",
      "logging.error_days",
      "logging.audit_days",
      "logging.authority.key_rotation_days",
      "logging.authority.deleted_lookup_days",
      "logging.authority.pre_delete_history_days",
    ],
    "1〜3650 日の整数を指定してください。Authority の監査保持日数は削除後の照会日数と削除前の履歴日数の合計以上にしてください。",
  ),
];

pub fn setting_hint(
  key: &str,
) -> Option<(&'static str, &'static str)> {
  HINTS.iter().find_map(|(names, hint)| {
    names
      .iter()
      .copied()
      .find(|&name| name == key)
      .map(|name| (name, *hint))
  })
}

pub(super) fn combined_setting(
  key: &str,
) -> Option<&'static str> {
  const LABELS: &[&str] = &[
    "TOKIO_WORKER_THREADS",
    "HOME",
    "SOUSARC_ROOT_DIR",
    "XDG_RUNTIME_DIR",
    "authority.session_idle_seconds / authority.session_max_idle_seconds",
    "auth.rp_id / auth.public_origin",
    "auth.smtp_tls / auth.smtp_host",
    "auth.smtp_tls / auth.smtp_host / auth.smtp_port",
    "auth.smtp_username_env / auth.smtp_password_env",
    "authority.cert、authority.key",
    "content.cert、content.key",
    "content.client_cert、content.client_key",
    "content.authority_url、authority.cert",
    "content.authority_ca、authority.cert",
    "authority.client_ca、content.client_cert",
  ];
  LABELS.iter().copied().find(|&label| label == key)
}
