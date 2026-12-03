//! 認証済みの文書取得、サンプル投入、検索。
#![forbid(unsafe_code)]

mod api;
mod catalog;
pub mod hooks;
mod index;
mod mutations;
mod search;
mod seed;

pub use api::{router, router_with_dictionary};
pub use index::reindex;
pub use mutations::editor_router;
pub use seed::{seed_sprites, seed_sprites_with_fresh_keys};

#[cfg(test)]
mod tests;
