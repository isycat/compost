//! Official components for the Compost UI framework.
//!
//! The crate root provides layout and content primitives shared by every
//! design system. Design-system components live in their own modules:
//! [`md3`] implements Material Design 3, and [`experiment::hig`] contains
//! experimental Apple Human Interface Guidelines components.
//!
//! Built-in labels follow the language registered with the application entry.
//!
//! # Usage
//!
//! First, add the package (recommended) or render module provided by this crate
//! at application entry.
//!
//! ```no_run
//! use compost_components::md3::theme::{MaterialTheme, material_theme};
//! use compost_components::md3::text::text;
//!
//! #[compost_ui::compost]
//! fn app() {
//!     material_theme()
//!         .theme(|| MaterialTheme::default())
//!         .child(|| {
//!             text("Hello from Compost");
//!         });
//! }
//!
//! use compost_ui::EntryPoint;
//!
//! #[compost_ui::entry]
//! pub fn run() -> EntryPoint {
//!     EntryPoint::new(app).package(compost_components::ComponentsPackage)
//! }
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     run().run_desktop()?;
//!     Ok(())
//! }
//! ```
#![deny(
    missing_docs,
    clippy::unwrap_used,
    rustdoc::broken_intra_doc_links,
    rustdoc::invalid_rust_codeblocks,
    rustdoc::invalid_html_tags
)]
// Resolving `Send`/`Sync` for the GPU handles stored by pipeline types recurses
// deep enough inside `wgpu` to hit the solver's recursion limit. Raise the limit
// so auto traits resolve without falling back to the depth guard.
#![recursion_limit = "512"]

pub mod animated_visibility;
pub mod animation;
pub mod boxed;
pub mod bring_into_view;
pub mod canvas;
pub mod column;
pub mod experiment;
pub mod flow_column;
pub mod flow_row;
pub mod fonts;
pub mod image;
pub mod image_vector;
pub mod kept_content;
mod layout_flex;
mod lazy_shared;
pub mod md3;
#[cfg(test)]
mod modal_focus;
pub mod modifier;
mod nested_scroll;
mod overlay_semantics;
mod padding_utils;
pub mod pager;
pub mod painter;
pub mod pipelines;
pub mod popup_alignment;
pub mod pos_misc;
pub mod res;
pub mod row;
pub mod spacer;

#[cfg(test)]
mod test_utils;

use compost_platform::PlatformPackage;
use compost_ui::{
    CompostPackage, EntryRegistry,
    render::{PipelineContext, RenderModule},
};

pub use compost_foundation::{alignment, shape_def};

/// Render module for registering all Compost component pipelines.
#[derive(Default, Clone, PartialEq, Copy)]
pub struct CompostComponents;

impl RenderModule for CompostComponents {
    fn supports_srgb_scene(&self) -> bool {
        true
    }

    fn register_pipelines(&self, context: &mut PipelineContext<'_>) {
        pipelines::register_pipelines(context);
    }
}

/// Package that registers the components module and required platform services.
#[derive(Clone, PartialEq, Default, Copy)]
pub struct ComponentsPackage;

impl ComponentsPackage {
    /// Creates a package that registers components and required platform
    /// plugins.
    pub fn new() -> Self {
        Self
    }
}

impl CompostPackage for ComponentsPackage {
    fn register(self, registry: &mut EntryRegistry) {
        pipelines::text::pipeline::preload_system_fonts();
        registry.register_package(PlatformPackage);
        registry.add_module(CompostComponents);
    }
}
