//! Fractional geometry and uniform coordinate transformations.
//!
//! ## Usage
//!
//! Map local control geometry into window coordinates without changing layout
//! units.

use crate::{Px, PxPosition, PxRect, PxSize};

/// A rectangle in fractional physical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FloatRect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Horizontal extent.
    pub width: f32,
    /// Vertical extent.
    pub height: f32,
}

impl FloatRect {
    /// An empty rectangle at the origin.
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    /// Creates a rectangle from a fractional origin and integer layout size.
    pub fn from_position_size(position: PxPosition, size: PxSize) -> Self {
        Self {
            x: position.x,
            y: position.y,
            width: size.width.0 as f32,
            height: size.height.0 as f32,
        }
    }

    /// Returns the smallest integer rectangle containing this rectangle.
    pub fn outward(self) -> PxRect {
        let x = self.x.floor() as i32;
        let y = self.y.floor() as i32;
        let right = (self.x + self.width).ceil() as i32;
        let bottom = (self.y + self.height).ceil() as i32;
        PxRect {
            x: Px(x),
            y: Px(y),
            width: Px(right.saturating_sub(x).max(0)),
            height: Px(bottom.saturating_sub(y).max(0)),
        }
    }

    /// Rounds an origin and layout extents to the nearest integer pixels.
    pub fn rounded(self) -> PxRect {
        PxRect {
            x: Px(self.x.round() as i32),
            y: Px(self.y.round() as i32),
            width: Px(self.width.round() as i32),
            height: Px(self.height.round() as i32),
        }
    }

    /// Returns whether a point is inside the rectangle, excluding its far
    /// edges.
    pub fn contains(self, point: PxPosition) -> bool {
        point.x >= self.x
            && point.y >= self.y
            && point.x < self.x + self.width
            && point.y < self.y + self.height
    }

    /// Returns the positive-area intersection of two rectangles.
    pub fn intersection(self, other: Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = (self.x + self.width).min(other.x + other.width);
        let bottom = (self.y + self.height).min(other.y + other.height);
        (right > x && bottom > y).then_some(Self {
            x,
            y,
            width: right - x,
            height: bottom - y,
        })
    }
}

impl From<PxRect> for FloatRect {
    fn from(rect: PxRect) -> Self {
        Self {
            x: rect.x.0 as f32,
            y: rect.y.0 as f32,
            width: rect.width.0 as f32,
            height: rect.height.0 as f32,
        }
    }
}

/// A positive uniform scale and clockwise rotation followed by a translation in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalToWindow {
    scale: f32,
    axis: [f32; 2],
    translation: PxPosition,
}

impl Default for LocalToWindow {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl LocalToWindow {
    /// The identity coordinate transformation.
    pub const IDENTITY: Self = Self {
        scale: 1.0,
        axis: [1.0, 0.0],
        translation: PxPosition::ZERO,
    };

    /// Creates a finite, invertible uniform coordinate transformation.
    pub fn new(scale: f32, translation: PxPosition) -> Option<Self> {
        (scale.is_finite()
            && scale > 0.0
            && scale.recip().is_finite()
            && translation.x.is_finite()
            && translation.y.is_finite())
        .then_some(Self {
            scale,
            translation,
            ..Self::IDENTITY
        })
    }

    /// Scales local coordinates uniformly around a fixed local point.
    pub fn scale_around(scale: f32, pivot: PxPosition) -> Option<Self> {
        Self::new(
            scale,
            PxPosition::from_f32_xy(pivot.x * (1.0 - scale), pivot.y * (1.0 - scale)),
        )
    }

    /// Rotates local coordinates clockwise by degrees around a fixed local point.
    pub fn rotate_around(degrees: f32, pivot: PxPosition) -> Option<Self> {
        let axis = match degrees.rem_euclid(360.0) {
            0.0 => [1.0, 0.0],
            90.0 => [0.0, 1.0],
            180.0 => [-1.0, 0.0],
            270.0 => [0.0, -1.0],
            _ if degrees.is_finite() => {
                let (sin, cos) = (degrees % 360.0).to_radians().sin_cos();
                [cos, sin]
            }
            _ => return None,
        };
        let rotation = Self {
            axis,
            ..Self::IDENTITY
        };
        let translation = pivot - rotation.map_vector(pivot);
        (translation.x.is_finite() && translation.y.is_finite()).then_some(rotation.at(translation))
    }

    pub(crate) fn rotated(self) -> bool {
        self.axis != [1.0, 0.0]
    }

    pub(crate) fn at(self, translation: PxPosition) -> Self {
        Self {
            translation,
            ..self
        }
    }

    pub(crate) fn rotation_only(self) -> Self {
        Self {
            axis: self.axis,
            ..Self::IDENTITY
        }
    }

    /// Returns the uniform scale.
    pub const fn scale(self) -> f32 {
        self.scale
    }

    /// Returns the mapped local origin.
    pub const fn translation(self) -> PxPosition {
        self.translation
    }

    /// Maps a local point into window coordinates.
    pub fn map_point(self, point: PxPosition) -> PxPosition {
        self.translation + self.map_vector(point)
    }

    /// Maps a local displacement into window coordinates.
    pub fn map_vector(self, vector: PxPosition) -> PxPosition {
        if !self.rotated() {
            return PxPosition::from_f32_xy(vector.x * self.scale, vector.y * self.scale);
        }
        let [cos, sin] = self.axis;
        PxPosition::from_f32_xy(
            (cos * vector.x - sin * vector.y) * self.scale,
            (sin * vector.x + cos * vector.y) * self.scale,
        )
    }

    /// Maps a window point into local coordinates.
    pub fn inverse_point(self, point: PxPosition) -> PxPosition {
        self.inverse_vector(point - self.translation)
    }

    /// Maps a window displacement into local coordinates.
    pub fn inverse_vector(self, vector: PxPosition) -> PxPosition {
        if !self.rotated() {
            return PxPosition::from_f32_xy(vector.x / self.scale, vector.y / self.scale);
        }
        let [cos, sin] = self.axis;
        PxPosition::from_f32_xy(
            (cos * vector.x + sin * vector.y) / self.scale,
            (cos * vector.y - sin * vector.x) / self.scale,
        )
    }

    /// Composes a child transformation followed by this transformation.
    pub fn compose(self, child: Self) -> Option<Self> {
        let mut result = Self::new(self.scale * child.scale, self.map_point(child.translation))?;
        result.axis = if !child.rotated() {
            self.axis
        } else if !self.rotated() {
            child.axis
        } else {
            let [a, b] = self.axis;
            let [c, d] = child.axis;
            let (x, y) = (a * c - b * d, b * c + a * d);
            let length = x.hypot(y);
            [x / length, y / length]
        };
        Some(result)
    }

    /// Moves the local origin without changing the scale.
    pub fn with_local_origin(self, origin: PxPosition) -> Self {
        self.at(self.map_point(origin))
    }

    /// Returns the scaled lengths of the local horizontal and vertical axes.
    pub fn map_size(self, size: PxSize) -> [f32; 2] {
        [
            size.width.0 as f32 * self.scale,
            size.height.0 as f32 * self.scale,
        ]
    }

    /// Returns the axis-aligned window bounds of a local rectangle.
    pub fn map_rect(self, rect: FloatRect) -> FloatRect {
        let origin = self.map_point(PxPosition::from_f32_xy(rect.x, rect.y));
        if !self.rotated() {
            return FloatRect {
                x: origin.x,
                y: origin.y,
                width: rect.width * self.scale,
                height: rect.height * self.scale,
            };
        }
        let horizontal = self.map_vector(PxPosition::from_f32_xy(rect.width, 0.0));
        let vertical = self.map_vector(PxPosition::from_f32_xy(0.0, rect.height));
        FloatRect {
            x: origin.x + horizontal.x.min(0.0) + vertical.x.min(0.0),
            y: origin.y + horizontal.y.min(0.0) + vertical.y.min(0.0),
            width: horizontal.x.abs() + vertical.x.abs(),
            height: horizontal.y.abs() + vertical.y.abs(),
        }
    }

    /// Returns the axis-aligned local bounds of a window rectangle.
    pub fn inverse_rect(self, rect: FloatRect) -> FloatRect {
        if !self.rotated() {
            let origin = self.inverse_point(PxPosition::from_f32_xy(rect.x, rect.y));
            return FloatRect {
                x: origin.x,
                y: origin.y,
                width: rect.width / self.scale,
                height: rect.height / self.scale,
            };
        }
        self.inverse().map_rect(rect)
    }

    /// Maps this local coordinate space into another local space in the same window.
    pub fn relative_to(self, other: Self) -> Option<Self> {
        other.inverse().compose(self)
    }

    /// The same mapping into a space whose origin stands at `origin` of this one's.
    pub(crate) fn seen_from(self, origin: PxPosition) -> Self {
        Self {
            translation: self.translation - origin,
            ..self
        }
    }

    pub(crate) fn inverse(self) -> Self {
        Self {
            scale: self.scale.recip(),
            axis: [self.axis[0], -self.axis[1]],
            translation: self.inverse_point(PxPosition::ZERO),
        }
    }
}

/// Local layout dimensions and their exact placement in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutCoordinates {
    /// Unscaled physical layout dimensions.
    pub local_size: PxSize,
    /// Coordinate transformation for this layout node.
    pub local_to_window: LocalToWindow,
    /// What the nodes around this one leave to be seen, in the window, where they cut it.
    pub clip: Option<FloatRect>,
    /// The node this one is laid out in.
    pub parent: Option<ParentCoordinates>,
}

/// [`LayoutCoordinates`] of the node another one is laid out in, as its children see it: within its
/// padding, and moved along with what it scrolls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParentCoordinates {
    /// Unscaled physical layout dimensions.
    pub local_size: PxSize,
    /// Coordinate transformation for that node.
    pub local_to_window: LocalToWindow,
    /// What the nodes around it leave to be seen, in the window, where they cut it.
    pub clip: Option<FloatRect>,
}

impl LayoutCoordinates {
    /// Returns the exact bounds of this layout node in the window.
    pub fn window_bounds(self) -> FloatRect {
        self.local_to_window.map_rect(FloatRect::from_position_size(
            PxPosition::ZERO,
            self.local_size,
        ))
    }

    /// Returns the coordinates that the node this one is laid out in gives its children: within its
    /// padding, and moved along with what it scrolls.
    pub fn parent_layout_coordinates(self) -> Option<Self> {
        self.parent.map(|parent| Self {
            local_size: parent.local_size,
            local_to_window: parent.local_to_window,
            clip: parent.clip,
            parent: None,
        })
    }

    /// Returns the bounds in the window of the part that the nodes around this one leave to be
    /// seen, which are empty where they leave none.
    pub fn bounds_in_window(self) -> FloatRect {
        let bounds = self.window_bounds();
        match self.clip {
            Some(clip) => bounds.intersection(clip).unwrap_or_default(),
            None => bounds,
        }
    }

    /// Converts a point of `source` to this node's own coordinates.
    pub fn local_position_of(self, source: Self, point: PxPosition) -> PxPosition {
        self.local_to_window
            .inverse_point(source.local_to_window.map_point(point))
    }

    /// Returns the bounds of `source` in this node's own coordinates, without clipping them.
    pub fn local_bounding_box_of(self, source: Self) -> FloatRect {
        self.local_to_window.inverse_rect(source.window_bounds())
    }
}

#[derive(Clone, Copy, PartialEq)]
struct ScaleChildren(f32);

impl crate::BuildModifierNode for ScaleChildren {
    fn apply(&self, runtime: &mut crate::runtime::CompostRuntime) {
        runtime.set_current_children_scale(self.0);
    }
}

#[derive(Clone, Copy, PartialEq)]
struct ScaleLayout(f32);

impl crate::LayoutPolicy for ScaleLayout {
    fn measure(
        &self,
        scope: &mut crate::layout::MeasureScope<'_>,
    ) -> Result<crate::LayoutResult, crate::MeasurementError> {
        let children = scope.children();
        if children.is_empty() {
            return Ok(crate::LayoutResult::new(crate::ComputedData {
                width: scope.parent_constraint().width().min,
                height: scope.parent_constraint().height().min,
            }));
        }
        if children.len() != 1 {
            return Err(crate::MeasurementError::MeasureFnFailed(
                "A scale boundary requires exactly one layout child".to_owned(),
            ));
        }
        let parent = *scope.parent_constraint().as_ref();
        let inverse_axis = |axis: crate::AxisConstraint| {
            let max = axis
                .max
                .map(|value| Px((value.0 as f32 / self.0).floor() as i32));
            let min = Px((axis.min.0 as f32 / self.0).ceil() as i32);
            crate::AxisConstraint::new(max.map_or(min, |max| min.min(max)), max)
        };
        let constraint = crate::Constraint {
            width: inverse_axis(parent.width),
            height: inverse_axis(parent.height),
        };
        let child = children[0].measure(scope, &constraint)?;
        let size = crate::ComputedData {
            width: parent
                .width
                .clamp(Px((child.width.0 as f32 * self.0).ceil() as i32)),
            height: parent
                .height
                .clamp(Px((child.height.0 as f32 * self.0).ceil() as i32)),
        };
        let mut result = crate::LayoutResult::new(size);
        result.place_child(child, PxPosition::ZERO);
        Ok(result)
    }
}

/// Uniformly scales one layout child, for example to fit an interactive preview.
///
/// `scale` must be finite, positive, and invertible.
#[crate::compost]
pub fn scaled_box(scale: f32, child: Option<crate::RenderSlot>) {
    let transform = LocalToWindow::new(scale, PxPosition::ZERO)
        .expect("Scale must be finite, positive, and invertible");
    let child = child.unwrap_or_else(crate::RenderSlot::empty);
    crate::layout::layout(ScaleLayout(transform.scale()))
        .modifier(crate::Modifier::new().push_build(ScaleChildren(transform.scale())))
        .child(move || child.render());
}

#[derive(Clone, Copy, PartialEq)]
struct Rotate(f32);

impl crate::PlacementModifierNode for Rotate {
    fn transform_position(&self, position: PxPosition) -> PxPosition {
        position
    }

    fn transform_layer(&self, size: PxSize, _: PxPosition) -> LocalToWindow {
        let center = PxPosition::from_f32_xy(size.width.to_f32() * 0.5, size.height.to_f32() * 0.5);
        LocalToWindow::rotate_around(self.0, center).expect("finite rotation")
    }
}

/// Rotates content clockwise around its measured center while preserving its layout space.
/// The outer modifier applies to the unrotated layout. Content drawing, pointer coordinates,
/// focus, and accessibility bounds follow the rotation. Native platform views cannot be
/// rendered into a rotated layer.
#[crate::compost]
pub fn rotated_box(
    degrees: f32,
    modifier: Option<crate::Modifier>,
    child: Option<crate::RenderSlot>,
) {
    assert!(degrees.is_finite(), "rotation must be finite");
    let child = child.unwrap_or_else(crate::RenderSlot::empty);
    crate::layout::layout(crate::layout::Stack)
        .modifier(modifier.unwrap_or_default())
        .child(move || {
            rotated_content(degrees, child.clone());
        });
}

#[crate::compost]
fn rotated_content(degrees: f32, child: crate::RenderSlot) {
    crate::layout::layout(crate::layout::Stack)
        .modifier(crate::Modifier::new().push_placement(Rotate(degrees)))
        .child(child);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_scale_preserves_exact_control_geometry_and_outward_clip() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let transform = LocalToWindow::new(0.625, PxPosition::from_f32_xy(10.25, 20.5))
            .expect("test fixture provides from_f32_xy");
        let bounds = transform.map_rect(FloatRect::from_position_size(
            PxPosition::ZERO,
            PxSize::new(Px(240), Px(56)),
        ));
        assert_eq!(
            bounds,
            FloatRect {
                x: 10.25,
                y: 20.5,
                width: 150.0,
                height: 35.0
            }
        );
        assert_eq!(
            bounds.outward(),
            PxRect {
                x: Px(10),
                y: Px(20),
                width: Px(151),
                height: Px(36)
            }
        );
        assert_eq!(
            transform.map_point(PxPosition::from_f32_xy(52.0, 0.0)).x,
            42.75
        );
        assert_eq!(
            transform.inverse_point(PxPosition::from_f32_xy(40.25, 35.5)),
            PxPosition::from_f32_xy(48.0, 24.0)
        );
    }

    #[test]
    fn nested_uniform_transforms_compose_once_and_reject_noninvertible_values() {
        let _runtime_session = crate::RuntimeSession::new();
        let _runtime_scope = _runtime_session.enter();
        let parent = LocalToWindow::new(0.5, PxPosition::from_f32_xy(10.25, 20.5))
            .expect("test fixture provides from_f32_xy");
        let child = LocalToWindow::new(1.25, PxPosition::from_f32_xy(8.0, 12.0))
            .expect("test fixture provides from_f32_xy");
        let combined = parent
            .compose(child)
            .expect("test fixture provides compose");
        assert_eq!(
            combined.map_point(PxPosition::from_f32_xy(16.0, 24.0)),
            PxPosition::from_f32_xy(24.25, 41.5)
        );
        for scale in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::from_bits(1)] {
            assert!(LocalToWindow::new(scale, PxPosition::ZERO).is_none());
        }
    }
}

#[cfg(all(test, feature = "testing"))]
#[path = "geometry_tests.rs"]
mod layout_tests;
