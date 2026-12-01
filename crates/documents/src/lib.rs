//! 認証済みの文書取得、サンプル投入、前方一致検索。
#![forbid(unsafe_code)]

mod api;
mod catalog;
mod index;
mod seed;

pub use api::router;
pub use index::reindex;
pub use seed::seed_sprites;

#[cfg(test)]
mod tests;
