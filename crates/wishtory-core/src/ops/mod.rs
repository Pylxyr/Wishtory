//! What the app does with the parts of this crate, one file per kind of work. `app.rs` puts them behind one handle.

mod files;
pub mod refresh;
pub mod releases;

pub use files::{export_file, import_file, import_text};
