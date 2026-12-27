//! Game data that ships with the app and is updated between app releases: items, banners and rules.
//!
//! * [`Feed`]: a signed JSON document, checked against the key built into the app (`feed.rs`).
//! * [`Catalog`], [`BannerSet`] and [`Manifest`]: what three of the four documents say. The fourth is
//!   `rules::RuleSet`.
//! * [`Source`]: where published documents are downloaded from.
//! * [`FeedStore`]: the copy of one document in use, and the signed copies kept on disk.
//! * [`ReleaseStore`]: a manifest and the three documents it names, which are only ever used together.
//!
//! An app stays installed for longer than a game stays the same, so a document may say things this version has
//! never heard of. Unknown fields and trait values are ignored, and a row that cannot be used is left out. What a
//! document is, and every length and count, is still checked: only its publisher can sign one, but a mistake there
//! must not reach the screen or fill the memory.

mod banners;
mod feed;
mod items;
mod manifest;
mod release;
mod source;
mod store;
#[cfg(test)]
pub(crate) mod testkit;

pub(crate) use banners::is_clock;
pub use banners::{BannerEntry, BannerSet, BannerStore};
pub use feed::Feed;
pub(crate) use feed::{read_document, read_entries, read_rows};
pub use items::{Catalog, CatalogItem, CatalogStore};
pub use manifest::{ChangeEntry, ChangeScope, Components, Manifest, Severity};
pub use release::{
    Applied, CheckOutcome, CheckStatus, Envelopes, Feeds, HistoryEntry, ReleaseStore, StagedRelease,
};
pub use source::{HttpSource, Source, SourceError};
pub use store::FeedStore;
