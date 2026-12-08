//! Capabilities chosen by the connector after it establishes the read scope.
use crate::SearchRequest;
use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
pub struct SearchProfile {
  pub methods: &'static [&'static str],
  pub preprocess: &'static [&'static str],
}

const LITERAL: &[&str] = &["exact", "prefix", "partial"];

impl SearchProfile {
  pub const CROSS_WORKSHOP: Self = Self {
    methods: LITERAL,
    preprocess: &["whitespace"],
  };

  pub fn for_scope(
    cross_scope: bool,
    has_dictionary: bool,
  ) -> Self {
    if cross_scope {
      return Self::CROSS_WORKSHOP;
    }
    Self {
      methods: &[
        "exact", "prefix", "partial", "regex", "distance",
        "bm25", "vector",
      ],
      preprocess: if has_dictionary {
        &["whitespace", "identity", "raw", "lines", "lindera"]
      } else {
        &["whitespace", "identity", "raw", "lines"]
      },
    }
  }

  /// A connector can enforce a narrower profile before passing a request to run.
  pub fn check(
    self,
    request: &SearchRequest,
  ) -> Result<(), String> {
    if !self.preprocess.contains(
      &request.preprocess.as_deref().unwrap_or("whitespace"),
    ) {
      return Err(
        "unsupported preprocessing for this search scope"
          .into(),
      );
    }
    let allowed = |method: &str| self.methods.contains(&method);
    let supported = match &request.methods {
      Some(methods) => methods.keys().all(|m| allowed(m)),
      None => LITERAL.iter().all(|m| allowed(m)),
    };
    if !supported {
      return Err(
        "unsupported method for this search scope".into(),
      );
    }
    Ok(())
  }
}
