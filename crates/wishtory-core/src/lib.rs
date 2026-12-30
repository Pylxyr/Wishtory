// Wishtory core: SAFETY MODEL
// -----------------------------------------------------------------------------
// * Game files are accessed READ-ONLY, and only from Rust (discover.rs, authkey.rs).
// * We never attach to / inject into / talk to the game process.
// * We never write to game folders, never set proxies, never require admin rights.
// * All network traffic goes through one client (net/): the official HoYoverse history API (fetch.rs), the
//   signed game catalog (catalog/), a version check of this project's GitHub releases (update.rs) and item
//   pictures from enka.network, Paimon.moe's GitHub repository and HoYoverse's wiki (art.rs), which are then
//   kept on this PC.
//   None of them is sent an account or wish data. The page in the window reaches no server itself.
// * Cloud backup (cloud/) is OFF until the person signs in to Google. Then, and only then, wish
//   history is uploaded, encrypted on this PC with the person's passphrase, to the hidden app-data
//   folder of their own Google Drive. The Google sign-in and passphrase are kept in the operating
//   system's credential store, never in a file.
// -----------------------------------------------------------------------------
//! UI-agnostic core of Wishtory. A front end (the Tauri shell) opens an [`app::App`] once and calls its methods;
//! nothing in this crate knows about windows or toolkits.
//!
//! How a pull travels: `fetch` or `uigf` reads it, `identity` says which item it is, `db` saves it, `banners` and
//! `odds` know the rules of the game, `analysis` counts, `insights` puts the result in the form of the contract.

#[macro_use]
pub mod logging;
pub mod about;
pub mod analysis;
pub mod app;
pub mod art;
pub mod authkey;
pub mod banners;
pub mod catalog;
pub mod clock;
pub mod cloud;
pub mod contract;
pub mod db;
pub mod discover;
pub mod error;
pub mod fetch;
pub mod fsutil;
pub mod identity;
pub mod impact;
mod import_progress;
pub mod insights;
pub mod models;
pub mod net;
pub mod nickname;
pub mod odds;
pub mod ops;
pub mod paimon_items;
pub mod place;
pub mod pull_id;
pub mod rules;
pub mod schedule;
pub mod settings;
pub mod uigf;
pub mod update;
#[cfg(unix)]
mod wine;
