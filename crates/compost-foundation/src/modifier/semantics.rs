//! Semantics modifiers for accessibility metadata.
//!
//! ## Usage
//!
//! Attach roles, labels, validation state, and testing tags to component
//! subtrees.

use compost_ui::{
    AccessibilityActionHandler, AccessibilityNode, Callback, SemanticsModifierNode,
    accesskit::{Action, Live, Role, Toggled},
    modifier::ModifierCapabilityExt as _,
};

use super::layout::Padding;

/// Arguments for the `semantics` modifier.
#[derive(Clone)]
pub struct SemanticsArgs {
    /// Optional accessibility role.
    pub role: Option<Role>,
    /// Optional label announced by assistive technologies.
    pub label: Option<String>,
    /// Optional description announced by assistive technologies.
    pub description: Option<String>,
    /// Optional value text.
    pub value: Option<String>,
    /// Optional numeric value.
    pub numeric_value: Option<f64>,
    /// Optional numeric range.
    pub numeric_range: Option<(f64, f64)>,
    /// Whether the node is focusable.
    pub focusable: bool,
    /// Whether the node is focused.
    pub focused: bool,
    /// Optional toggled state.
    pub toggled: Option<Toggled>,
    /// Optional validation failure associated with the current value.
    pub invalid: Option<compost_ui::accesskit::Invalid>,
    /// Whether this item is selected, when selection applies to its role.
    pub selected: Option<bool>,
    /// Whether a disclosure control is expanded.
    pub expanded: Option<bool>,
    /// Kind of popup opened by this control.
    pub has_popup: Option<compost_ui::accesskit::HasPopup>,
    /// Whether the node is disabled.
    pub disabled: bool,
    /// Whether the node is hidden from accessibility.
    pub hidden: bool,
    /// Whether this dialog blocks interaction with the rest of the window.
    pub modal: bool,
    /// Custom accessibility actions.
    pub actions: Vec<Action>,
    /// What an assistive technology's click does, for a control that hears its presses itself.
    pub on_click: Option<Callback>,
    /// Optional testing tag (mapped to the accessibility key).
    pub test_tag: Option<String>,
    /// Optional padding applied to semantic bounds.
    pub bounds_padding: Option<Padding>,
    /// Whether a screen reader is told of what is within this node too, which it is
    /// unless this says otherwise.
    pub merge_descendants: bool,
    /// Optional state description.
    pub state_description: Option<String>,
    /// Optional role description for custom controls.
    pub role_description: Option<String>,
    /// Optional tooltip text.
    pub tooltip: Option<String>,
    /// Live region politeness.
    pub live: Option<Live>,
    /// Optional heading level (1-based).
    pub heading_level: Option<u32>,
    /// Optional scroll ranges.
    pub scroll_x: Option<(f64, f64, f64)>,
    /// Optional scroll Y range as `(value, min, max)`.
    pub scroll_y: Option<(f64, f64, f64)>,
    /// Optional numeric step/jump for range controls.
    pub numeric_value_step: Option<f64>,
    /// Optional numeric jump value for page-wise changes.
    pub numeric_value_jump: Option<f64>,
    /// Optional collection info (rows, cols, hierarchical).
    pub collection_info: Option<(usize, usize, bool)>,
    /// Optional collection item info (row_index, row_span, col_index, col_span,
    /// heading).
    pub collection_item_info: Option<(usize, usize, usize, usize, bool)>,
}

impl SemanticsArgs {
    /// Semantics that only name the node.
    pub fn labelled(label: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            ..Self::default()
        }
    }

    /// Semantics that stand in place of all that is within the node.
    pub fn clear() -> Self {
        Self {
            merge_descendants: false,
            ..Default::default()
        }
    }
}

/// Says nothing, and leaves a screen reader what is within the node.
impl Default for SemanticsArgs {
    fn default() -> Self {
        Self {
            role: None,
            label: None,
            description: None,
            value: None,
            numeric_value: None,
            numeric_range: None,
            focusable: false,
            focused: false,
            toggled: None,
            invalid: None,
            selected: None,
            expanded: None,
            has_popup: None,
            disabled: false,
            hidden: false,
            modal: false,
            actions: Vec::new(),
            on_click: None,
            test_tag: None,
            bounds_padding: None,
            merge_descendants: true,
            state_description: None,
            role_description: None,
            tooltip: None,
            live: None,
            heading_level: None,
            scroll_x: None,
            scroll_y: None,
            numeric_value_step: None,
            numeric_value_jump: None,
            collection_info: None,
            collection_item_info: None,
        }
    }
}

struct SemanticsModifierNodeImpl {
    args: SemanticsArgs,
}

impl SemanticsModifierNode for SemanticsModifierNodeImpl {
    fn apply(
        &self,
        accessibility: &mut AccessibilityNode,
        action_handler: &mut Option<AccessibilityActionHandler>,
    ) {
        let SemanticsArgs {
            role,
            label,
            description,
            value,
            numeric_value,
            numeric_range,
            focusable,
            focused,
            toggled,
            invalid,
            selected,
            expanded,
            has_popup,
            disabled,
            hidden,
            modal,
            actions,
            on_click,
            test_tag,
            bounds_padding,
            merge_descendants,
            state_description,
            role_description,
            tooltip,
            live,
            heading_level,
            scroll_x,
            scroll_y,
            numeric_value_step,
            numeric_value_jump,
            collection_info,
            collection_item_info,
        } = &self.args;

        fn say<T: Clone>(slot: &mut Option<T>, said: &Option<T>) {
            if said.is_some() {
                slot.clone_from(said);
            }
        }

        // Several modifiers may each say a part, as a name beside what a press does, so
        // what this one leaves out stays as another said it.
        say(&mut accessibility.role, role);
        say(&mut accessibility.label, label);
        say(&mut accessibility.description, description);
        say(&mut accessibility.value, value);
        say(&mut accessibility.numeric_value, numeric_value);
        if let Some((min, max)) = numeric_range {
            accessibility.min_numeric_value = Some(*min);
            accessibility.max_numeric_value = Some(*max);
        }
        accessibility.focusable |= *focusable;
        accessibility.focused |= *focused;
        say(&mut accessibility.toggled, toggled);
        say(&mut accessibility.invalid, invalid);
        say(&mut accessibility.selected, selected);
        say(&mut accessibility.expanded, expanded);
        say(&mut accessibility.has_popup, has_popup);
        accessibility.disabled |= *disabled;
        accessibility.hidden |= *hidden;
        accessibility.modal |= *modal;
        for action in actions {
            if !accessibility.actions.contains(action) {
                accessibility.actions.push(*action);
            }
        }
        if let Some(on_click) = *on_click {
            if !accessibility.actions.contains(&Action::Click) {
                accessibility.actions.push(Action::Click);
            }
            let others = action_handler.take();
            *action_handler = Some(Box::new(move |action| {
                if action == Action::Click {
                    on_click.call();
                } else if let Some(others) = &others {
                    others(action);
                }
            }));
        }
        say(&mut accessibility.key, test_tag);
        accessibility.merge_descendants = *merge_descendants;
        say(&mut accessibility.state_description, state_description);
        say(&mut accessibility.role_description, role_description);
        say(&mut accessibility.tooltip, tooltip);
        say(&mut accessibility.live, live);
        say(&mut accessibility.heading_level, heading_level);
        say(&mut accessibility.scroll_x, scroll_x);
        say(&mut accessibility.scroll_y, scroll_y);
        say(&mut accessibility.numeric_value_step, numeric_value_step);
        say(&mut accessibility.numeric_value_jump, numeric_value_jump);
        say(&mut accessibility.collection_info, collection_info);
        say(
            &mut accessibility.collection_item_info,
            collection_item_info,
        );
        if let Some(padding) = bounds_padding {
            accessibility.bounds_padding = Some(compost_ui::accessibility::AccessibilityPadding {
                left: padding.left.into(),
                top: padding.top.into(),
                right: padding.right.into(),
                bottom: padding.bottom.into(),
            });
        }
    }
}

pub(crate) fn apply_semantics_modifier(
    base: compost_ui::Modifier,
    args: SemanticsArgs,
) -> compost_ui::Modifier {
    base.push_semantics(SemanticsModifierNodeImpl { args })
}
