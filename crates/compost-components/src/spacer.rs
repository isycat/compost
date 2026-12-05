//! An invisible component for creating empty space in a layout.
//!
//! ## Usage
//!
//! Use to add gaps between components or to create flexible, expanding regions.
use compost_ui::{
    ComputedData, LayoutResult, MeasurementError, Modifier, compost, layout::MeasureScope,
};

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct SpacerLayout;

impl compost_ui::LayoutPolicy for SpacerLayout {
    fn measure(&self, input: &mut MeasureScope<'_>) -> Result<LayoutResult, MeasurementError> {
        Ok(LayoutResult::new(ComputedData::min_from_constraint(
            input.parent_constraint().as_ref(),
        )))
    }
}

/// # spacer
///
/// Renders an empty, flexible space to influence layout.
///
/// ## Usage
///
/// Add fixed-size gaps or create flexible space that pushes other components
/// apart.
///
/// ## Parameters
///
/// - `modifier` — modifier chain applied to the spacer node.
///
/// ## Examples
///
/// ```
/// use compost_components::{row::row, spacer::spacer, md3::text::text};
/// use compost_foundation::modifier::ModifierExt as _;
/// use compost_ui::Modifier;
///
/// # use compost_ui::compost;
/// # #[compost]
/// # fn component() {
/// row().children(|| {
///     text("Left");
///     spacer().modifier(Modifier::new().weight(1.0));
///     text("Right");
/// });
/// # }
/// ```
#[compost]
pub fn spacer(modifier: Option<Modifier>) {
    compost_ui::layout::layout(SpacerLayout).modifier(modifier.unwrap_or_default());
}
