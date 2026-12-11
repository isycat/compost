use compost_components::md3::{
    modifier::ModifierExt as _, ripple_state::RippleState, theme::ContentColor,
};
use compost_foundation::modifier::{InteractionState, ModifierExt as _};
use compost_ui::{
    Callback, Dp, Modifier,
    modifier::{BuildModifierNode, ModifierBuildContext, ModifierCapabilityExt as _},
};

use crate::{decoration::rounded, selection::material_click_args};

/// Clips the node to an 8 dp rounded rectangle, with a bounded ripple when clickable.
pub fn clickable_modifier(base: Modifier, on_click: Option<Callback>) -> Modifier {
    let clipped = base.clip_shape(rounded(Dp(8.0)));
    if let Some(on_click) = on_click {
        clipped.push_build(ClickIndication(on_click))
    } else {
        clipped
    }
}

struct ClickIndication(Callback);

impl BuildModifierNode for ClickIndication {
    fn materialize(&self, context: &mut ModifierBuildContext) -> Option<Modifier> {
        let color = context.context::<ContentColor>().map_or_else(
            || ContentColor::default().current,
            |content| content.with(|color| color.current),
        );
        let interaction = context.state(InteractionState::new);
        let ripple = context.state(RippleState::new);
        Some(
            Modifier::new()
                .clickable(material_click_args(self.0, interaction, ripple))
                .ripple_indication(interaction, ripple, color),
        )
    }
}

#[cfg(test)]
mod tests {
    use compost_components::md3::text::text;
    use compost_ui::{
        Color, PxPosition, State,
        accesskit::Action,
        compost, provide_context,
        testing::{TestProbe, UiTest},
    };

    use super::*;

    #[compost]
    fn click_target(enabled: State<bool>, clicks: TestProbe<usize>) {
        provide_context(
            ContentColor {
                current: Color::WHITE,
            },
            move || {
                let click = if enabled.get() {
                    let clicks = clicks.clone();
                    Some(Callback::new(move || clicks.with_mut(|count| *count += 1)))
                } else {
                    None
                };
                text("Target").modifier(clickable_modifier(
                    Modifier::new().size(Dp(80.0), Dp(36.0)),
                    click,
                ));
            },
        );
    }

    #[test]
    fn nullable_click_modifier_only_activates_when_the_callback_is_present() {
        let clicks = TestProbe::new(0);
        let ui = UiTest::new().viewport(120, 80);
        let enabled = ui.state(false);
        let mut ui = ui.content(|| click_target(enabled, clicks.clone()));
        ui.frame();
        let (_, target) = ui.accessibility_node("Target");
        let bounds = target.bounds().expect("target layout");
        let center = PxPosition::from_f32_xy(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );
        assert!(!target.supports_action(Action::Click));
        ui.click_at(center);
        assert_eq!(clicks.get(), 0);

        ui.run(|| enabled.set(true));
        ui.frame();
        let (_, target) = ui.accessibility_node("Target");
        assert!(target.supports_action(Action::Click));
        assert_eq!(target.bounds(), Some(bounds));
        ui.click_at(center);
        assert_eq!(clicks.get(), 1);

        ui.run(|| enabled.set(false));
        ui.frame();
        ui.click_at(center);
        let (_, target) = ui.accessibility_node("Target");
        assert!(!target.supports_action(Action::Click));
        assert_eq!(target.bounds(), Some(bounds));
        assert_eq!(clicks.get(), 1);
    }
}
