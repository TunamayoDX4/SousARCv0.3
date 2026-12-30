use sousarc_startup::{
  StartupError, catch_startup_panic, runtime_failure,
};
use std::{env, num::NonZeroUsize, panic};

/// Call from the binary entry point, before starting other application threads.
pub fn startup_runtime()
-> Result<tokio::runtime::Runtime, StartupError> {
  const WORKER_THREADS: &str = "TOKIO_WORKER_THREADS";
  let mut builder = tokio::runtime::Builder::new_multi_thread();
  match env::var(WORKER_THREADS) {
    Err(env::VarError::NotPresent) => {}
    value => {
      // Tokio は不正な環境変数の値を含むメッセージでパニックする。
      let threads = value
        .ok()
        .and_then(|value| value.parse::<NonZeroUsize>().ok())
        .ok_or_else(|| {
          StartupError::new(
            "実行環境の初期化",
            "ワーカースレッド数を正の整数として読み取れません。",
            "1 以上の整数（例 4）を指定するか、この環境変数を削除してください。",
          )
          .with_setting(WORKER_THREADS)
        })?;
      builder.worker_threads(threads.get());
    }
  }
  // Tokio can panic while spawning the runtime's worker threads.
  catch_startup_panic(panic::AssertUnwindSafe(|| {
    builder.enable_all().build()
  }))?
  .map_err(|error| runtime_failure(&error))
}
