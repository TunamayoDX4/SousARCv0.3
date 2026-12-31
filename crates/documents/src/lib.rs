//! 認証済みの文書取得、サンプル投入、検索。
#![forbid(unsafe_code)]

mod api;
mod catalog;
mod external;
pub mod hooks;
mod index;
mod mutations;
mod observe;
mod search;
mod seed;

pub use api::{router, router_with_dictionary};
pub use external::{
  BrowseSessionLimits, external_read_router,
  external_read_router_with_hop_limit,
  external_read_router_with_limits, grant_target_visible,
  start_browse_session_cleanup,
};
pub use index::reindex;

/// 移行後、ユーザーのログインを待たずに古い世代の索引を再構築する。
pub async fn prepare_search_index(
  store: &sousarc_store::SharedStore,
  owner: uuid::Uuid,
  max_bytes: usize,
) -> anyhow::Result<()> {
  index::ensure_current(store, owner, max_bytes).await
}
pub use mutations::{
  editor_router, external_write_router, transfer_router,
};
pub use seed::{seed_sprites, seed_sprites_with_fresh_keys};

#[cfg(test)]
mod tests;
