use sousarc_auth::{Auth, AuthConfig};
use sousarc_logging::{
  EmitFailure, Logger, LoggingSettings, Prepared, Service,
  Sink, audit::AuditHandle,
};
use sousarc_store::SharedStore;
use std::{
  path::Path,
  sync::{Arc, Mutex},
};

#[derive(Default)]
pub struct Capture(pub Mutex<Vec<Prepared>>);

#[async_trait::async_trait]
impl Sink for Capture {
  fn try_submit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    self.0.lock().unwrap().push(item);
    Ok(())
  }

  async fn deliver(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    self.try_submit(item)
  }
}

pub fn logger(sink: Arc<Capture>) -> Logger {
  Logger::new(
    Service::Authority,
    LoggingSettings::for_service(Service::Authority),
    sink,
  )
  .unwrap()
}

pub async fn audit(
  store: &SharedStore,
  data: &Path,
) -> (Logger, AuditHandle, Arc<Capture>) {
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(
      data,
      std::fs::Permissions::from_mode(0o700),
    )
    .unwrap();
  }
  let capture = Arc::new(Capture::default());
  let logger = logger(capture.clone());
  let audit =
    AuditHandle::open(store.clone(), logger.clone(), data)
      .await
      .unwrap();
  assert!(audit.destination().is_some());
  (logger, audit, capture)
}

pub async fn auth(
  store: SharedStore,
  data: &Path,
  config: AuthConfig,
  issuer: &str,
) -> anyhow::Result<Auth> {
  let (logger, audit, _) = audit(&store, data).await;
  Auth::from_prepared_authority_observed(
    store,
    config.prepare()?,
    issuer,
    logger,
    audit,
  )
  .await
}
