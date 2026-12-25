//! Shared foundational modifier extensions.
//!
//! ## Usage
//!
//! Attach reusable layout, interaction, and semantics behavior to any subtree.

mod activation;
mod insets;
mod interaction;
mod keys;
mod layout;
mod semantics;
mod visual;

use compost_ui::{AxisConstraint, Dp, Modifier, Px, State, modifier::ModifierCapabilityExt as _};

use crate::{alignment::Alignment, shape_def::Shape};

use layout::{
    AspectRatioModifierNode, ConstraintModifierNode, DefaultMinSizeModifierNode,
    MaxIntrinsicWidthModifierNode, MinIntrinsicHeightModifierNode, MinimumInteractiveModifierNode,
    OffsetModifierNode, PaddingModifierNode, RequiredSizeModifierNode,
    WrapContentHeightModifierNode,
};
use visual::{
    AlphaGradientModifierNode, AlphaModifierNode, BlurModifierNode, ClipModifierNode,
    GraphicsLayerNode, LayerModifierNode, ShapeClipModifierNode,
};

pub use interaction::{
    ClickableArgs, CombinedClickableArgs, DragDelta, DraggableArgs, InteractionState,
    InteractionVisualState, PointerEventContext, SelectableArgs, ToggleableArgs,
};
pub use keys::KeyEvent;
pub use layout::{
    AlignmentParentData, LayoutId, MatchParentSize, MinimumInteractiveComponentEnforcement, Padding,
    WeightParentData,
};
pub use semantics::SemanticsArgs;
pub use visual::GraphicsLayer;

/// Shared modifier extensions that are not tied to a specific design system.
pub trait ModifierExt {
    /// Pads and consumes the space not already occupied by enclosing inset modifiers.
    fn window_insets_padding(self, insets: compost_ui::WindowInsets) -> Modifier;

    /// Marks inset space as occupied for nested padding and size modifiers.
    fn consume_window_insets(self, insets: compost_ui::WindowInsets) -> Modifier;

    /// Sets width to the remaining left window inset.
    fn window_insets_left_width(self, insets: compost_ui::WindowInsets) -> Modifier;

    /// Sets height to the remaining top window inset.
    fn window_insets_top_height(self, insets: compost_ui::WindowInsets) -> Modifier;

    /// Sets width to the remaining right window inset.
    fn window_insets_right_width(self, insets: compost_ui::WindowInsets) -> Modifier;

    /// Sets height to the remaining bottom window inset.
    fn window_insets_bottom_height(self, insets: compost_ui::WindowInsets) -> Modifier;

    /// Adds padding around the content.
    fn padding(self, padding: Padding) -> Modifier;

    /// Adds symmetric padding on all edges.
    fn padding_all(self, padding: Dp) -> Modifier;

    /// Adds symmetric padding for horizontal and vertical edges.
    fn padding_symmetric(self, horizontal: Dp, vertical: Dp) -> Modifier;

    /// Offsets the content without affecting layout size.
    fn offset(self, x: Dp, y: Dp) -> Modifier;

    /// Draws this node over the siblings with a lower index, and over those with the same
    /// one before it, and offers it the pointer first. It is 0 unless said otherwise.
    fn z_index(self, z_index: f32) -> Modifier;

    /// Multiplies the opacity of the subtree by `alpha`.
    fn alpha(self, alpha: f32) -> Modifier;

    /// Draws the node `scale` times as large about its center, as laid out otherwise.
    /// The pointer, focus, and accessibility bounds follow what is drawn.
    ///
    /// `scale` must be finite and above 0.
    fn scale(self, scale: f32) -> Modifier;

    /// Draws the node turned clockwise by `degrees` about its center, as laid out
    /// otherwise. The pointer, focus, and accessibility bounds follow what is drawn.
    ///
    /// `degrees` must be finite.
    fn rotate(self, degrees: f32) -> Modifier;

    /// Draws the node as `layer` says, as laid out otherwise. What `layer` reads may change
    /// without anything being built or laid out again. The pointer, focus, and accessibility
    /// bounds follow what is drawn.
    fn graphics_layer(self, layer: impl Fn() -> GraphicsLayer + 'static) -> Modifier;

    /// Names the node for the layout around it, which finds it by
    /// `child.parent_data::<LayoutId>(scope)`.
    fn layout_id(self, id: impl Into<std::sync::Arc<str>>) -> Modifier;

    /// Hears each key while the node or anything within it has the keyboard, after what
    /// is within it. `handler` answers whether it had a use for the key, which nothing
    /// around the node hears then.
    fn on_key_event(self, handler: impl Fn(&KeyEvent) -> bool + 'static) -> Modifier;

    /// [`on_key_event`](Self::on_key_event) before what is within the node hears the key.
    fn on_preview_key_event(self, handler: impl Fn(&KeyEvent) -> bool + 'static) -> Modifier;

    /// Masks the enclosed drawing with a vertical fade, opaque between the two fractional stops.
    fn vertical_alpha_mask(self, fade_in_end: f32, fade_out_start: f32) -> Modifier;

    /// Masks the enclosed drawing from top to bottom by the opacity between stops, each a
    /// share of the height and the opacity there, in order. `stops` is given the height in
    /// pixels, and where it answers with full opacity throughout nothing is masked.
    fn vertical_alpha_gradient(self, stops: impl Fn(f32) -> [[f32; 2]; 6] + 'static) -> Modifier;

    /// Gaussian-blurs an isolated layer without clipping the effect to its bounds.
    ///
    /// The radius has no effect on layout or pointer geometry. Very large
    /// radii are capped at 64 window pixels of standard deviation.
    fn blur_unbounded(self, radius: Dp) -> Modifier;

    /// Clips descendants to this modifier's bounds.
    fn clip_to_bounds(self) -> Modifier;

    /// Clips this node and its descendants to a shape without resizing content.
    fn clip_shape(self, shape: Shape) -> Modifier;

    /// Constrains the content to an exact size when possible.
    fn size(self, width: Dp, height: Dp) -> Modifier;

    /// Pins the content to an exact size and centers it within the size the parent can allocate.
    fn required_size(self, width: Dp, height: Dp) -> Modifier;

    /// Pins the content width regardless of incoming constraints.
    fn required_width(self, width: Dp) -> Modifier;

    /// Pins the content height regardless of incoming constraints.
    fn required_height(self, height: Dp) -> Modifier;

    /// Applies a default minimum size only when the incoming axis leaves the
    /// minimum open, so an explicit outer size always wins.
    fn default_min_size(self, min_width: Dp, min_height: Dp) -> Modifier;

    /// Constrains the content to an exact width when possible.
    fn width(self, width: Dp) -> Modifier;

    /// Sizes content to a positive width-to-height ratio, trying the width bounds first.
    fn aspect_ratio(self, ratio: f32) -> Modifier;

    /// Constrains the content to an exact height when possible.
    fn height(self, height: Dp) -> Modifier;

    /// Constrains the height to the wrapped content's minimum at the available width.
    fn min_intrinsic_height(self) -> Modifier;

    /// Uses the content's natural width, as if nothing limited it, within the parent
    /// constraints. Content that fills its width then fills that one.
    fn max_intrinsic_width(self) -> Modifier;

    /// Measures content without the incoming minimum height and aligns it in the resulting space.
    /// With `unbounded` set, the content can exceed the available height.
    fn wrap_content_height(self, alignment: Alignment, unbounded: bool) -> Modifier;

    /// Constrains the content size within optional min/max bounds.
    fn size_in(
        self,
        min_width: Option<Dp>,
        max_width: Option<Dp>,
        min_height: Option<Dp>,
        max_height: Option<Dp>,
    ) -> Modifier;

    /// Applies explicit width/height interval constraints.
    fn constrain(self, width: Option<AxisConstraint>, height: Option<AxisConstraint>) -> Modifier;

    /// Fills the available width within parent bounds.
    fn fill_max_width(self) -> Modifier;

    /// Fills a fraction of the finite maximum width, rounded to the nearest pixel
    /// and constrained to the incoming width interval. Unbounded widths are left unchanged.
    fn fill_max_width_fraction(self, fraction: f32) -> Modifier;

    /// Fills the available height within parent bounds.
    fn fill_max_height(self) -> Modifier;

    /// Fills the available size within parent bounds.
    fn fill_max_size(self) -> Modifier;

    /// Fills a fraction of each bounded axis and preserves unbounded axes.
    fn fill_max_size_fraction(self, fraction: f32) -> Modifier;

    /// Enforces a minimum interactive size by expanding and centering content.
    fn minimum_interactive_component_size(self) -> Modifier;

    /// Provides weighted parent data for row and column layouts.
    fn weight(self, weight: f32) -> Modifier;

    /// Shares the remaining main-axis space and optionally allows a smaller child.
    fn weight_with_fill(self, weight: f32, fill: bool) -> Modifier;

    /// Aligns the child within a box, or across the cross axis of a row or column.
    fn align(self, alignment: Alignment) -> Modifier;

    /// Sizes this child to the final size of its enclosing box without contributing to that size.
    fn match_parent_size(self) -> Modifier;

    /// Emits drag deltas for free-form dragging.
    fn draggable(self, args: DraggableArgs) -> Modifier;

    /// Publishes pointer hover to an interaction state without adding an activation action.
    fn hoverable(self, interaction: State<InteractionState>, enabled: bool) -> Modifier;

    /// Handles pointer clicks, keyboard activation, focus, and accessibility actions.
    fn clickable(self, args: ClickableArgs) -> Modifier;

    /// Handles clicks and long clicks with keyboard and accessibility actions.
    /// A recognized long click suppresses the click on release.
    fn combined_clickable(self, args: CombinedClickableArgs) -> Modifier;

    /// Handles boolean changes and publishes checked or toggled accessibility state.
    fn toggleable(self, args: ToggleableArgs) -> Modifier;

    /// Handles selection and publishes the selected state, or checked state for radio buttons.
    fn selectable(self, args: SelectableArgs) -> Modifier;

    /// Prevents cursor events from propagating to components behind this
    /// subtree without consuming changes observed by descendant gestures.
    fn block_touch_propagation(self) -> Modifier;

    /// Marks this subtree as a draggable window region. On macOS, double-clicking
    /// the region follows the system title bar preference.
    fn window_drag_region(self) -> Modifier;

    /// Attaches accessibility semantics metadata to this subtree.
    fn semantics(self, args: SemanticsArgs) -> Modifier;

    /// Clears descendant semantics and applies the provided metadata.
    fn clear_and_set_semantics(self, args: SemanticsArgs) -> Modifier;
}

impl ModifierExt for Modifier {
    fn window_insets_padding(self, insets: compost_ui::WindowInsets) -> Modifier {
        self.push_layout(insets::InsetPadding {
            insets,
            consume_only: false,
        })
    }
    fn consume_window_insets(self, insets: compost_ui::WindowInsets) -> Modifier {
        self.push_layout(insets::InsetPadding {
            insets,
            consume_only: true,
        })
    }
    fn window_insets_left_width(self, insets: compost_ui::WindowInsets) -> Modifier {
        self.push_layout(insets::InsetSize { insets, edge: 0 })
    }
    fn window_insets_top_height(self, insets: compost_ui::WindowInsets) -> Modifier {
        self.push_layout(insets::InsetSize { insets, edge: 1 })
    }
    fn window_insets_right_width(self, insets: compost_ui::WindowInsets) -> Modifier {
        self.push_layout(insets::InsetSize { insets, edge: 2 })
    }
    fn window_insets_bottom_height(self, insets: compost_ui::WindowInsets) -> Modifier {
        self.push_layout(insets::InsetSize { insets, edge: 3 })
    }

    fn padding(self, padding: Padding) -> Modifier {
        self.push_layout(PaddingModifierNode { padding })
    }

    fn padding_all(self, padding: Dp) -> Modifier {
        self.padding(Padding::all(padding))
    }

    fn padding_symmetric(self, horizontal: Dp, vertical: Dp) -> Modifier {
        self.padding(Padding::symmetric(horizontal, vertical))
    }

    fn offset(self, x: Dp, y: Dp) -> Modifier {
        self.push_placement(OffsetModifierNode { x, y })
    }

    fn z_index(self, z_index: f32) -> Modifier {
        self.push_parent_value(compost_ui::modifier::ZIndex(z_index))
    }

    fn alpha(self, alpha: f32) -> Modifier {
        let alpha = alpha.clamp(0.0, 1.0);
        if alpha == 1.0 {
            return self;
        }

        self.push_draw(AlphaModifierNode(compost_ui::render::AlphaMask::Uniform(
            alpha,
        )))
    }

    fn scale(self, scale: f32) -> Modifier {
        if scale == 1.0 {
            return self;
        }
        self.push_placement(LayerModifierNode::Scale(scale))
    }

    fn rotate(self, degrees: f32) -> Modifier {
        if degrees == 0.0 {
            return self;
        }
        self.push_placement(LayerModifierNode::Rotate(degrees))
    }

    fn graphics_layer(self, layer: impl Fn() -> GraphicsLayer + 'static) -> Modifier {
        self.push_placement(GraphicsLayerNode(layer))
    }

    fn layout_id(self, id: impl Into<std::sync::Arc<str>>) -> Modifier {
        self.push_parent_value(LayoutId(id.into()))
    }

    fn on_key_event(self, handler: impl Fn(&KeyEvent) -> bool + 'static) -> Modifier {
        keys::on_key_event(self, handler)
    }

    fn on_preview_key_event(self, handler: impl Fn(&KeyEvent) -> bool + 'static) -> Modifier {
        keys::on_preview_key_event(self, handler)
    }

    fn vertical_alpha_mask(self, fade_in_end: f32, fade_out_start: f32) -> Modifier {
        assert!(0.0 <= fade_in_end && fade_in_end <= fade_out_start && fade_out_start <= 1.0);
        self.push_draw(AlphaModifierNode(compost_ui::render::AlphaMask::Vertical(
            [fade_in_end, fade_out_start],
        )))
    }

    fn vertical_alpha_gradient(self, stops: impl Fn(f32) -> [[f32; 2]; 6] + 'static) -> Modifier {
        self.push_draw(AlphaGradientModifierNode(stops))
    }

    fn blur_unbounded(self, radius: Dp) -> Modifier {
        if radius.0.is_finite() && radius.0 > 0.0 {
            self.push_draw(BlurModifierNode(radius))
        } else {
            self
        }
    }

    fn clip_to_bounds(self) -> Modifier {
        self.push_draw(ClipModifierNode)
    }

    fn clip_shape(self, shape: Shape) -> Modifier {
        self.push_draw(ShapeClipModifierNode { shape })
    }

    fn default_min_size(self, min_width: Dp, min_height: Dp) -> Modifier {
        self.push_layout(DefaultMinSizeModifierNode {
            min_width,
            min_height,
        })
    }

    fn size(self, width: Dp, height: Dp) -> Modifier {
        let width_px: Px = width.into();
        let height_px: Px = height.into();
        self.push_layout(ConstraintModifierNode {
            width_override: Some(AxisConstraint::exact(width_px)),
            height_override: Some(AxisConstraint::exact(height_px)),
            fill_width: None,
            fill_height: None,
            enforce_incoming: true,
        })
    }

    fn required_size(self, width: Dp, height: Dp) -> Modifier {
        let width_px: Px = width.into();
        let height_px: Px = height.into();
        self.push_layout(RequiredSizeModifierNode {
            width: Some(AxisConstraint::exact(width_px)),
            height: Some(AxisConstraint::exact(height_px)),
        })
    }

    fn required_width(self, width: Dp) -> Modifier {
        let width_px: Px = width.into();
        self.push_layout(RequiredSizeModifierNode {
            width: Some(AxisConstraint::exact(width_px)),
            height: None,
        })
    }

    fn required_height(self, height: Dp) -> Modifier {
        let height_px: Px = height.into();
        self.push_layout(RequiredSizeModifierNode {
            width: None,
            height: Some(AxisConstraint::exact(height_px)),
        })
    }
    fn width(self, width: Dp) -> Modifier {
        let width_px: Px = width.into();
        self.push_layout(ConstraintModifierNode {
            width_override: Some(AxisConstraint::exact(width_px)),
            height_override: None,
            fill_width: None,
            fill_height: None,
            enforce_incoming: true,
        })
    }

    fn aspect_ratio(self, ratio: f32) -> Modifier {
        assert!(
            ratio.is_finite() && ratio > 0.0,
            "aspect ratio must be positive and finite"
        );
        self.push_layout(AspectRatioModifierNode { ratio })
    }

    fn height(self, height: Dp) -> Modifier {
        let height_px: Px = height.into();
        self.push_layout(ConstraintModifierNode {
            width_override: None,
            height_override: Some(AxisConstraint::exact(height_px)),
            fill_width: None,
            fill_height: None,
            enforce_incoming: true,
        })
    }

    fn wrap_content_height(self, alignment: Alignment, unbounded: bool) -> Modifier {
        self.push_layout(WrapContentHeightModifierNode {
            alignment,
            unbounded,
        })
    }

    fn size_in(
        self,
        min_width: Option<Dp>,
        max_width: Option<Dp>,
        min_height: Option<Dp>,
        max_height: Option<Dp>,
    ) -> Modifier {
        let width = AxisConstraint::new(
            min_width.map(Into::into).unwrap_or(Px::ZERO),
            max_width.map(Into::into),
        );
        let height = AxisConstraint::new(
            min_height.map(Into::into).unwrap_or(Px::ZERO),
            max_height.map(Into::into),
        );
        self.push_layout(ConstraintModifierNode {
            width_override: Some(width),
            height_override: Some(height),
            fill_width: None,
            fill_height: None,
            enforce_incoming: true,
        })
    }

    fn constrain(self, width: Option<AxisConstraint>, height: Option<AxisConstraint>) -> Modifier {
        self.push_layout(ConstraintModifierNode {
            width_override: width,
            height_override: height,
            fill_width: None,
            fill_height: None,
            enforce_incoming: false,
        })
    }

    fn min_intrinsic_height(self) -> Modifier {
        self.push_layout(MinIntrinsicHeightModifierNode)
    }

    fn max_intrinsic_width(self) -> Modifier {
        self.push_layout(MaxIntrinsicWidthModifierNode)
    }

    fn fill_max_width(self) -> Modifier {
        self.fill_max_width_fraction(1.0)
    }

    fn fill_max_width_fraction(self, fraction: f32) -> Modifier {
        self.push_layout(ConstraintModifierNode {
            width_override: None,
            height_override: None,
            fill_width: Some(fraction.clamp(0.0, 1.0)),
            fill_height: None,
            enforce_incoming: false,
        })
    }

    fn fill_max_height(self) -> Modifier {
        self.push_layout(ConstraintModifierNode {
            width_override: None,
            height_override: None,
            fill_width: None,
            fill_height: Some(1.0),
            enforce_incoming: false,
        })
    }

    fn fill_max_size(self) -> Modifier {
        self.fill_max_size_fraction(1.0)
    }

    fn fill_max_size_fraction(self, fraction: f32) -> Modifier {
        let fraction = fraction.clamp(0.0, 1.0);
        self.push_layout(ConstraintModifierNode {
            width_override: None,
            height_override: None,
            fill_width: Some(fraction),
            fill_height: Some(fraction),
            enforce_incoming: false,
        })
    }

    fn minimum_interactive_component_size(self) -> Modifier {
        self.push_layout(MinimumInteractiveModifierNode)
    }

    fn weight(self, weight: f32) -> Modifier {
        self.weight_with_fill(weight, true)
    }

    fn weight_with_fill(self, weight: f32, fill: bool) -> Modifier {
        self.push_parent_value(WeightParentData { weight, fill })
    }

    fn align(self, alignment: Alignment) -> Modifier {
        self.push_parent_value(AlignmentParentData { alignment })
    }

    fn match_parent_size(self) -> Modifier {
        self.push_parent_value(MatchParentSize)
    }

    fn draggable(self, args: DraggableArgs) -> Modifier {
        interaction::apply_draggable_modifier(self, args)
    }

    fn hoverable(self, interaction: State<InteractionState>, enabled: bool) -> Modifier {
        activation::with_hover_state(self, Some(interaction), enabled)
    }

    fn clickable(self, args: ClickableArgs) -> Modifier {
        self.push_build(activation::ClickableBuild {
            args,
            on_long_click: None,
            click_enabled: true,
        })
    }

    fn combined_clickable(self, args: CombinedClickableArgs) -> Modifier {
        self.push_build(activation::ClickableBuild {
            click_enabled: args.on_click.is_some(),
            on_long_click: args.on_long_click,
            args: ClickableArgs {
                on_click: args.on_click.unwrap_or_else(compost_ui::Callback::noop),
                enabled: args.enabled,
                block_input: args.block_input,
                on_press: args.on_press,
                on_release: args.on_release,
                role: args.role,
                label: args.label,
                description: args.description,
                interaction_state: args.interaction_state,
                focus_requester: args.focus_requester,
                focus_properties: args.focus_properties,
            },
        })
    }

    fn toggleable(self, args: ToggleableArgs) -> Modifier {
        self.push_build(activation::ToggleableBuild(args))
    }

    fn selectable(self, args: SelectableArgs) -> Modifier {
        self.push_build(activation::SelectableBuild(args))
    }

    fn block_touch_propagation(self) -> Modifier {
        interaction::apply_block_touch_propagation_modifier(self)
    }

    fn window_drag_region(self) -> Modifier {
        interaction::apply_window_drag_region_modifier(self)
    }

    fn semantics(self, args: SemanticsArgs) -> Modifier {
        semantics::apply_semantics_modifier(self, args)
    }

    fn clear_and_set_semantics(self, mut args: SemanticsArgs) -> Modifier {
        args.merge_descendants = false;
        semantics::apply_semantics_modifier(self, args)
    }
}
