//! Only direct authorization failures are negotiated. Keep error choices
//! local to the check that failed; never derive them from request values.
use super::{Error, RequestOAuth, consent};
use axum::{
  Form,
  extract::{
    OriginalUri, Query,
    rejection::{FormRejection, QueryRejection},
  },
  http::{HeaderMap, Method},
  response::{IntoResponse, Response},
};
use sousarc_logging::LogContext;
use sousarc_oauth_ui::problem::{
  Problem, Reason, Step, prefers_html,
};

pub(super) type PageResult = Result<Response, Failure>;

pub(super) struct Failure {
  error: Error,
  detail: Option<(Step, Reason)>,
}

impl Failure {
  pub(super) fn at(
    error: Error,
    step: Step,
    reason: Reason,
  ) -> Self {
    Self {
      error,
      detail: Some((step, reason)),
    }
  }

  pub(super) fn metadata(error: Error) -> Self {
    let reason = match error {
      Error::ClientAuth(_) => Reason::ClientAuthMethod,
      Error::Client => Reason::MetadataUnverified,
      Error::Service => Reason::MetadataUnavailable,
      _ => error.reason(),
    };
    Self::at(error, Step::Client, reason)
  }
}

impl<E: Into<Error>> From<E> for Failure {
  fn from(error: E) -> Self {
    Self {
      error: error.into(),
      detail: None,
    }
  }
}

impl Error {
  fn reason(self) -> Reason {
    match self {
      Self::Target => Reason::ResourceInvalid,
      Self::Scope => Reason::ScopeInvalid,
      Self::Forbidden => Reason::ConsentUnverified,
      Self::Login => Reason::SessionRequired,
      Self::Busy => Reason::Busy,
      Self::Service => Reason::Unavailable,
      Self::Unknown => Reason::ResultUnknown,
      Self::Client | Self::ClientAuth(_) => {
        Reason::MetadataUnverified
      }
      Self::RedirectMismatch => Reason::RedirectMismatch,
      Self::Request
      | Self::ResponseType
      | Self::Grant
      | Self::GrantType => Reason::RequestInvalid,
    }
  }
}

fn respond(
  result: PageResult,
  method: Method,
  headers: &HeaderMap,
  mount: &str,
) -> Response {
  let failure = match result {
    Ok(page) => return page,
    Err(failure) => failure,
  };
  let error = failure.error;
  let mut response = error.into_response();
  if method == Method::HEAD {
    return response;
  }
  let default_step = if method == Method::POST {
    Step::Consent
  } else {
    Step::Request
  };
  let (step, reason) =
    failure.detail.unwrap_or((default_step, error.reason()));
  Problem {
    step,
    reason,
    status: error.status(),
    error: error.name(),
    mount,
    inquiry: LogContext::current()
      .and_then(|ctx| ctx.inquiry_id()),
  }
  .present(prefers_html(headers), &mut response);
  response
}

pub(super) async fn authorize(
  RequestOAuth(s): RequestOAuth,
  method: Method,
  OriginalUri(uri): OriginalUri,
  headers: HeaderMap,
  query: Result<Query<consent::Authorization>, QueryRejection>,
) -> Response {
  let result = match query {
    Ok(Query(q)) => {
      consent::authorize(&s, uri, &headers, q).await
    }
    Err(_) if uri.query().is_none_or(str::is_empty) => {
      Err(Failure::at(
        Error::Request,
        Step::Request,
        Reason::RequestIncomplete,
      ))
    }
    Err(_) => Err(Error::Request.into()),
  };
  respond(result, method, &headers, s.auth.public_path())
}

pub(super) async fn decide(
  RequestOAuth(s): RequestOAuth,
  headers: HeaderMap,
  form: Result<Form<consent::Decision>, FormRejection>,
) -> Response {
  let result = consent::decide(&s, &headers, form).await;
  respond(result, Method::POST, &headers, s.auth.public_path())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::oauth::ClientAuthError;
  use axum::{body::to_bytes, http::header};
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[tokio::test]
  async fn metadata_errors_keep_the_protocol_and_audit_error() {
    for (error, reason) in [
      (Error::Client, "metadata_unverified"),
      (Error::Service, "metadata_unavailable"),
      (Error::Busy, "busy"),
      (
        Error::ClientAuth(ClientAuthError::Conflict),
        "client_auth_method",
      ),
      (
        Error::ClientAuth(ClientAuthError::Unsupported),
        "client_auth_method",
      ),
      (
        Error::ClientAuth(ClientAuthError::Invalid),
        "client_auth_method",
      ),
      (
        Error::ClientAuth(ClientAuthError::Secret),
        "client_auth_method",
      ),
    ] {
      for html in [true, false] {
        let mut headers = HeaderMap::new();
        if html {
          headers.insert(
            header::ACCEPT,
            "text/html".parse().unwrap(),
          );
        }
        let response = respond(
          Err(Failure::metadata(error)),
          Method::GET,
          &headers,
          "/sousarcv3",
        );
        assert_eq!(response.status(), error.status());
        let logged =
          response.extensions().get::<Error>().unwrap();
        assert_eq!(
          std::mem::discriminant(logged),
          std::mem::discriminant(&error)
        );
        if let (
          Error::ClientAuth(actual),
          Error::ClientAuth(expected),
        ) = (logged, error)
        {
          assert_eq!(*actual, expected);
        }
        assert_eq!(response.headers()[header::VARY], "Accept");
        let bytes = to_bytes(response.into_body(), 32 * 1024)
          .await
          .unwrap();
        let body = std::str::from_utf8(&bytes).unwrap();
        if html {
          assert!(body.contains(reason));
          assert!(body.contains(error.name()));
          assert!(!body.contains("CIMD_METHOD_"));
          assert!(!body.contains("CIMD_SECRET"));
          assert!(!body.contains("http-equiv=\"refresh\""));
        } else {
          assert_eq!(
            body,
            format!(r#"{{"error":"{}"}}"#, error.name())
          );
        }
      }
    }
  }
}
