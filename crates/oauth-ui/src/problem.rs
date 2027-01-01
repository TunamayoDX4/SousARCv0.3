//! Only public, fixed diagnostics belong in an authorization error page.
mod accept;
#[cfg(test)]
mod tests;

pub use accept::prefers_html;

use crate::{Screen, escape, page};
use axum::{
  http::{HeaderValue, StatusCode, header},
  response::Response,
};
use sousarc_log_schema::TraceId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
  Request,
  Client,
  Consent,
  Relay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
  RequestIncomplete,
  RequestInvalid,
  ClientIdInvalid,
  MetadataUnavailable,
  ClientAuthMethod,
  MetadataUnverified,
  RedirectInvalid,
  RedirectMismatch,
  ResourceInvalid,
  ScopeInvalid,
  SessionRequired,
  ConsentUnverified,
  TargetUnverified,
  Busy,
  Unavailable,
  ResultUnknown,
}

/// The mount comes from the validated public configuration. A request
/// without a trusted trace is still actionable, but has no inquiry ID.
pub struct Problem<'a> {
  pub step: Step,
  pub reason: Reason,
  pub status: StatusCode,
  /// Fixed error name from the public JSON response.
  pub error: &'static str,
  pub mount: &'a str,
  pub inquiry: Option<TraceId>,
}

impl Step {
  fn label(self) -> &'static str {
    match self {
      Self::Request => "接続の開始",
      Self::Client => "連携先の確認",
      Self::Consent => "許可内容の確認",
      Self::Relay => "認可リクエストの中継",
    }
  }
}

struct Guidance {
  code: &'static str,
  title: &'static str,
  summary: &'static str,
  action: &'static str,
  check: &'static str,
}

impl Problem<'_> {
  /// Keep the protocol status, response extensions (including audit
  /// decisions), and any existing Vary fields on either representation.
  pub fn present(&self, html: bool, response: &mut Response) {
    debug_assert!(response.status() == self.status);
    if html {
      let (parts, body) = self.render().into_parts();
      *response.body_mut() = body;
      let headers = response.headers_mut();
      headers.remove(header::CONTENT_LENGTH);
      headers.insert(
        header::CONTENT_TYPE,
        parts.headers[header::CONTENT_TYPE].clone(),
      );
    }
    response
      .headers_mut()
      .append(header::VARY, HeaderValue::from_static("Accept"));
  }

  fn guidance(&self) -> Guidance {
    use Reason::*;
    match self.reason {
      RequestIncomplete => Guidance {
        code: "request_incomplete",
        title: "接続に必要な情報が足りません",
        summary: "このページを直接開いても連携は始まりません。外部アプリから接続先や戻り先の情報を受け取る必要があります。",
        action: "連携したいアプリの設定を開き、SousARC への接続を開始してください。アプリから開いてもこの画面になる場合は、アプリの提供元にお問い合わせください。",
        check: "認可リクエストの生成と転送時のクエリの有無",
      },
      RequestInvalid if self.step == Step::Relay => Guidance {
        code: "request_invalid",
        title: "接続の要求を受け付けられませんでした",
        summary: "SousARC が認可リクエストを中継する前に、送信内容を確認できませんでした。",
        action: "連携元のアプリから接続をやり直してください。繰り返し表示される場合は、SousARC の管理者にお問い合わせください。",
        check: "転送先のパス、リクエスト本文のサイズ上限と読み取り状況",
      },
      RequestInvalid => Guidance {
        code: "request_invalid",
        title: "接続に必要な情報を確認できませんでした",
        summary: "アプリからの接続要求や同意画面の送信内容に、不足や形式の違いがある可能性があります。",
        action: "連携元のアプリから接続をやり直してください。繰り返し表示される場合は、アプリの提供元にお問い合わせください。",
        check: "必須項目、重複、長さ、応答形式、PKCE S256、フォーム形式",
      },
      ClientIdInvalid => Guidance {
        code: "client_id_invalid",
        title: "連携先を確認できませんでした",
        summary: "連携するアプリの識別情報を確認できませんでした。",
        action: "アプリの提供元に、下の問い合わせ情報をお伝えください。",
        check: "クライアント識別子の URL が満たすべき条件",
      },
      MetadataUnavailable => Guidance {
        code: "metadata_unavailable",
        title: "連携先を確認できませんでした",
        summary: "連携先の情報を取得できませんでした。SousARC と連携先の間で、一時的に通信できない可能性があります。",
        action: "しばらく待ち、連携元のアプリで接続をやり直してください。繰り返し表示される場合は、SousARC の管理者にお問い合わせください。",
        check: "CIMD 取得時の名前解決、接続、制限時間、受信状況",
      },
      ClientAuthMethod => Guidance {
        code: "client_auth_method",
        title: "連携を開始できませんでした",
        summary: "連携先と SousARC の両方で使える認証方式を確認できませんでした。この操作でアクセス権は付与されていません。",
        action: "アカウントの設定を変える必要はありません。SousARC の管理者か連携アプリの提供元に、下の問い合わせ情報をお伝えください。",
        check: "CIMD の認証方式の一覧と単数形の整合、認可サーバーとの共通方式",
      },
      MetadataUnverified => Guidance {
        code: "metadata_unverified",
        title: "連携先を確認できませんでした",
        summary: "アプリが公開している連携情報を確認できませんでした。",
        action: "アプリの提供元に、下の問い合わせ情報をお伝えください。",
        check: "CIMD の取得先、HTTP 状態、メディア型、サイズ、文書形式、識別子の一致",
      },
      RedirectInvalid => Guidance {
        code: "redirect_invalid",
        title: "アプリへの戻り先を確認できませんでした",
        summary: "連携のあとにアプリへ安全に戻れるか確認できませんでした。",
        action: "アプリの提供元に、下の問い合わせ情報をお伝えください。",
        check: "戻り先 URL の構文と許可条件",
      },
      RedirectMismatch => Guidance {
        code: "redirect_mismatch",
        title: "アプリへの戻り先を確認できませんでした",
        summary: "アプリが指定した戻り先が、登録されている戻り先と一致しませんでした。",
        action: "アプリの提供元に、下の問い合わせ情報をお伝えください。",
        check: "戻り先 URL と CIMD の登録値の照合",
      },
      ResourceInvalid => Guidance {
        code: "resource_invalid",
        title: "接続先を利用できません",
        summary: "アプリが指定した接続先を SousARC で確認できませんでした。",
        action: "アプリで接続先を確認してください。設定が分からない場合は、アプリの提供元にお問い合わせください。",
        check: "接続先と SousARC の公開 URL、配置パスの一致",
      },
      ScopeInvalid => Guidance {
        code: "scope_invalid",
        title: "要求された権限を利用できません",
        summary: "接続先で利用できる権限と、アプリが要求した権限が合わない可能性があります。",
        action: "アプリで接続先と必要な権限を確認してください。設定が分からない場合は、アプリの提供元にお問い合わせください。",
        check: "MCP の書き込み制限、権限の組み合わせと宣言上限",
      },
      SessionRequired => Guidance {
        code: "session_required",
        title: "ログインを確認できませんでした",
        summary: "同意の送信時に SousARC へのログインを確認できませんでした。",
        action: "SousARC にログインし、連携元のアプリから接続をやり直してください。",
        check: "同意の POST でのセッション確認",
      },
      ConsentUnverified => Guidance {
        code: "consent_unverified",
        title: "同意を確認できませんでした",
        summary: "この同意画面からの送信を受け付けられませんでした。期限が切れた場合や、すでに使った画面から送信した場合にも起こります。",
        action: "連携元のアプリから接続をやり直し、新しい同意画面で確認してください。",
        check: "フォームの送信元と同意の有効性、セッションとの対応",
      },
      TargetUnverified => Guidance {
        code: "target_unverified",
        title: "連携の対象を確認できませんでした",
        summary: "指定した対象へのアクセスを確認できませんでした。",
        action: "前の画面に戻り、種類と UUID を確認して入力し直してください。戻れない場合は、連携元のアプリから接続をやり直してください。",
        check: "対象の形式と利用可否",
      },
      Busy => Guidance {
        code: "busy",
        title: "連携の処理を続けられませんでした",
        summary: "SousARC が一時的に混み合っている可能性があります。",
        action: "時間をおいて、連携元のアプリから接続をやり直してください。繰り返し表示される場合は、SousARC の管理者にお問い合わせください。",
        check: "同意の待機数と CIMD の取得枠",
      },
      Unavailable if self.step == Step::Relay => Guidance {
        code: "unavailable",
        title: "連携の処理を続けられませんでした",
        summary: "SousARC の認可サーバーから応答を受け取れませんでした。",
        action: "時間をおいて、連携元のアプリから接続をやり直してください。繰り返し表示される場合は、SousARC の管理者にお問い合わせください。",
        check: "認可サーバーへの中継と応答の受信状況",
      },
      Unavailable => Guidance {
        code: "unavailable",
        title: "連携の処理を続けられませんでした",
        summary: "SousARC の連携機能が一時的に利用できない可能性があります。",
        action: "時間をおいて、連携元のアプリから接続をやり直してください。繰り返し表示される場合は、SousARC の管理者にお問い合わせください。",
        check: "保存と監査の稼働状況",
      },
      ResultUnknown => Guidance {
        code: "result_unknown",
        title: "連携の処理結果を確認できませんでした",
        summary: "この操作でアクセス権が付与されたか確認できませんでした。",
        action: "再送しないでください。発生時刻と下の問い合わせ情報を SousARC の管理者にお伝えください。",
        check: "同意の確定記録を先に照合し、認可サーバーからの応答を確認",
      },
    }
  }

  fn render(&self) -> Response {
    let guidance = self.guidance();
    let step = self.step.label();
    let inquiry = self
      .inquiry
      .map(|id| {
        format!(
          "<dt>問い合わせ ID</dt><dd><code>{}</code></dd>",
          escape(id.as_str())
        )
      })
      .unwrap_or_default();
    let body = format!(
      r#"
<p class="sub">{summary}</p>
<h2>次にできること</h2>
<p>{action}</p>
<details><summary>問い合わせ情報を表示</summary>
<dl>
<dt>処理</dt><dd>{step}</dd>
<dt>エラー</dt><dd><code>{error}</code>（HTTP {status}）</dd>
<dt>理由コード</dt><dd><code>{code}</code></dd>
<dt>開発者の確認点</dt><dd>{check}</dd>
{inquiry}
</dl>
<p class="hint">この欄だけを共有してください。アドレスバーの URL やログイン情報は送らないでください。</p>
</details>
<div class="actions"><a class="call" href="{mount}/">SousARC を開く</a></div>"#,
      summary = guidance.summary,
      action = guidance.action,
      error = escape(self.error),
      status = self.status.as_u16(),
      code = guidance.code,
      check = guidance.check,
      mount = escape(self.mount),
    );
    let mut response =
      page(Screen::Error(step), guidance.title, &body);
    *response.status_mut() = self.status;
    response
  }
}
