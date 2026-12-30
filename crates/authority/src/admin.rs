//! Local operations only. The production ledger is controlled by root
//! and the service account cannot modify it or redirect its lookup.
use super::{Command, Failure};
use sousarc_config::AuthorityFile;
use sousarc_layout::Layout;
use sousarc_logging::{LogContext, writer::Writer};

#[cfg(target_os = "linux")]
mod local;
#[cfg(target_os = "linux")]
pub(crate) use local::run;

#[cfg(not(target_os = "linux"))]
pub(crate) async fn run(
  _: Command,
  _: &Layout,
  _: AuthorityFile,
  _: &LogContext,
  _: &Writer,
) -> Result<(), Failure> {
  Err(sousarc_logging::Code::AuditLookupDenied.into())
}
