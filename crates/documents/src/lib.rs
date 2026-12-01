//! 認証済みの文書取得、サンプル投入、前方一致検索。
#![forbid(unsafe_code)]

mod api;
mod catalog;
pub mod hooks;
mod index;
mod seed;

pub use api::router;
pub use index::reindex;
pub use seed::{seed_sprites, seed_sprites_with_fresh_keys};

#[cfg(test)]
mod tests;
