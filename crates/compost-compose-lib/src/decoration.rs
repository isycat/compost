use compost_foundation::shape_def::{RoundedCorner, Shape};
use compost_ui::Dp;

pub(crate) use compost_components::modifier::TintGradient;

pub(crate) fn rounded(radius: Dp) -> Shape {
    let c = RoundedCorner::manual(radius, 2.0);
    Shape::RoundedRectangle {
        top_left: c,
        top_right: c,
        bottom_left: c,
        bottom_right: c,
    }
}
