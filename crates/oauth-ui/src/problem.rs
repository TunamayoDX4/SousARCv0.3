//! Only public, fixed diagnostics belong in an authorization error page.
use axum::http::StatusCode;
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
  pub error: &'static str,
  pub mount: &'a str,
  pub inquiry: Option<TraceId>,
}
