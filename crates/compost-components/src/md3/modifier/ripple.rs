use compost_foundation::modifier::InteractionState;
use compost_ui::{
    BuildModifierNode, Color, DrawModifierContent, DrawModifierContext, DrawModifierNode, Modifier,
    ModifierBuildContext, State, modifier::ModifierCapabilityExt as _,
};

use crate::{
    animation::run_frames,
    md3::ripple_state::RippleState,
    pipelines::shape::command::{RippleProps, ShapeCommand},
};

#[derive(Clone, PartialEq)]
pub(super) struct RippleIndication {
    pub interaction: State<InteractionState>,
    pub ripple: State<RippleState>,
    pub color: Color,
}

impl BuildModifierNode for RippleIndication {
    fn materialize(&self, context: &mut ModifierBuildContext) -> Option<Modifier> {
        if self.ripple.with(|ripple| ripple.animation().is_some()) {
            context.launch(run_frames(self.ripple, RippleState::advance));
        }
        Some(Modifier::new().push_draw(self.clone()))
    }
}

impl DrawModifierNode for RippleIndication {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        content.draw(ctx.render_input);

        let alpha = self.interaction.with(InteractionState::state_layer_alpha);
        let ripple = self
            .ripple
            .with(RippleState::animation)
            .map_or_else(RippleProps::default, |animation| {
                animation.props(self.color, true)
            });
        if alpha > 0.0 || ripple.alpha > 0.0 {
            ctx.render_input
                .metadata_mut()
                .fragment_mut()
                .push_draw_command(ShapeCommand::RippleRect {
                    color: self.color.with_alpha(alpha),
                    corner_radii: [0.0; 4],
                    corner_g2: [2.0; 4],
                    ripple,
                });
        }
    }
}
