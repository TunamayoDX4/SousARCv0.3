use crate::{Category, Code, Service};
use std::{
  fmt,
  io::{self, Write},
};

/// Only fixed labels and a bounded aggregate cross stderr.
#[derive(Clone, Copy)]
pub struct LogWrapperDiagnostic {
  code: Code,
  service: Option<Service>,
  category: Option<Category>,
  count: Option<u32>,
}

impl LogWrapperDiagnostic {
  pub const fn new(code: Code) -> Self {
    Self {
      code,
      service: None,
      category: None,
      count: None,
    }
  }
  pub const fn service(mut self, value: Service) -> Self {
    self.service = Some(value);
    self
  }
  pub const fn category(mut self, value: Category) -> Self {
    self.category = Some(value);
    self
  }
  pub const fn count(mut self, value: u32) -> Self {
    self.count = Some(value);
    self
  }
}

impl fmt::Display for LogWrapperDiagnostic {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "SousARC {}", self.code)?;
    if let Some(s) = self.service {
      write!(f, " service={s}")?
    }
    if let Some(c) = self.category {
      write!(f, " category={c}")?
    }
    if let Some(n) = self.count {
      write!(f, " count={n}")?
    }
    Ok(())
  }
}

pub fn diagnose(diagnostic: LogWrapperDiagnostic) {
  let _ = write_diagnostic(diagnostic);
}

#[expect(
  clippy::disallowed_methods,
  reason = "Only typed, fixed diagnostics cross stderr"
)]
pub(crate) fn write_diagnostic(
  diagnostic: LogWrapperDiagnostic,
) -> io::Result<()> {
  writeln!(io::stderr().lock(), "{diagnostic}")
}
