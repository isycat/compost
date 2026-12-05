//! Platform services for Compost applications.
//!
//! ## Usage
//!
//! Register platform services like the clipboard at app startup.
#![deny(
    missing_docs,
    clippy::unwrap_used,
    rustdoc::broken_intra_doc_links,
    rustdoc::invalid_rust_codeblocks,
    rustdoc::invalid_html_tags
)]

pub mod clipboard;
pub mod window;

use compost_ui::{CompostPackage, EntryRegistry};

pub use clipboard::{Clipboard, ClipboardPlugin};

/// Package that registers platform plugins.
#[derive(Clone, Debug, Default)]
pub struct PlatformPackage;

impl PlatformPackage {
    /// Creates a platform package.
    pub fn new() -> Self {
        Self
    }
}

impl CompostPackage for PlatformPackage {
    fn register(self, registry: &mut EntryRegistry) {
        registry.register_plugin(ClipboardPlugin::new());
    }
}
