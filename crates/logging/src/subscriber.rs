//! The binary installs this subscriber once, after its safe
//! startup diagnostics are ready. Libraries and tests use
//! explicit scopes instead of altering the process default.
use crate::EmitFailure;
use tracing::{
  Event, Metadata, Subscriber, subscriber::Interest,
};
use tracing_subscriber::{
  Layer, Registry,
  layer::{Context, SubscriberExt},
};

struct Scope;

impl<S: Subscriber> Layer<S> for Scope {
  fn register_callsite(
    &self,
    meta: &'static Metadata<'static>,
  ) -> Interest {
    if allowed(meta) {
      Interest::always()
    } else {
      Interest::never()
    }
  }

  fn enabled(
    &self,
    meta: &Metadata<'_>,
    _: Context<'_, S>,
  ) -> bool {
    allowed(meta)
  }

  fn event_enabled(
    &self,
    _: &Event<'_>,
    _: Context<'_, S>,
  ) -> bool {
    false
  }
}

fn allowed(meta: &Metadata<'_>) -> bool {
  meta.is_span()
    && meta.target() == "sousarc::scope"
    && meta.fields().is_empty()
}

/// Install only the empty-span registry. An existing global
/// subscriber is a startup error.
pub fn install() -> Result<(), EmitFailure> {
  tracing::subscriber::set_global_default(
    Registry::default().with(Scope),
  )
  .map_err(|_| EmitFailure::Invalid)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  #[expect(
    clippy::disallowed_methods,
    reason = "Exercise the production filter with nonprinting canaries"
  )]
  fn only_empty_scope_spans_are_enabled() {
    tracing::subscriber::with_default(
      Registry::default().with(Scope),
      || {
        assert!(!tracing::span!(target: "sousarc::scope",tracing::Level::TRACE, "operation").is_disabled());
        assert!(tracing::span!(target: "sousarc::scope",tracing::Level::TRACE, "operation", field = tracing::field::Empty).is_disabled());
        assert!(
          tracing::span!(target: "other",tracing::Level::ERROR, "operation")
            .is_disabled()
        );
        assert!(
          !tracing::event_enabled!(target: "sousarc::scope", tracing::Level::ERROR)
        );
      },
    );
  }
}
