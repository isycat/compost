//! Fade, slide, and size transitions for conditional content.

use compost_ui::{
    DrawModifierContent, DrawModifierContext, DrawModifierNode, LayoutModifier,
    LayoutModifierChild, LayoutModifierInput, LayoutResult, MeasurementError, Modifier, Px,
    PxPosition, RenderSlot, State, compost, launch,
    modifier::{FocusModifierExt as _, ModifierCapabilityExt as _},
    remember,
    render::AlphaMask,
    with_frame_time,
};

use crate::{
    alignment::Alignment,
    animation::{
        AnimationSpec,
        material_motion::{Scalar, Spec},
    },
    boxed::boxed,
};

/// Effects to apply when content becomes visible or disappears.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct VisibilityTransition {
    alpha: Option<f32>,
    vertical_fraction: f32,
    resize: Option<VerticalResize>,
    spec: Option<AnimationSpec>,
}

#[derive(Clone, Copy, PartialEq)]
struct VerticalResize {
    fraction: f32,
    alignment: Alignment,
    clip: bool,
}

impl VisibilityTransition {
    /// Opens from nothing, or closes to it, with `edge` staying where it is and the rest clipped.
    pub fn resize_from(edge: Alignment) -> Self {
        Self::default().resize_vertically(0.0, edge, true)
    }

    /// Moves as `spec` says, instead of on a spring.
    pub fn animate_with(self, spec: AnimationSpec) -> Self {
        Self {
            spec: Some(spec),
            ..self
        }
    }

    fn spec(self, threshold: f64) -> Spec {
        self.spec
            .map_or(Spec::VisibilitySpring { threshold }, |spec| {
                spec.within(threshold)
            })
    }

    /// Fades between zero opacity and full opacity.
    pub const fn fade() -> Self {
        Self {
            alpha: Some(0.0),
            vertical_fraction: 0.0,
            resize: None,
            spec: None,
        }
    }

    /// Adds vertical motion by a fraction of the content's full height.
    ///
    /// Positive fractions place hidden content below its visible position.
    pub fn slide_vertically(self, fraction: f32) -> Self {
        Self {
            vertical_fraction: if fraction.is_finite() { fraction } else { 0.0 },
            ..self
        }
    }

    /// Expands from or shrinks to a fraction of the content's full height.
    ///
    /// The alignment sets the fixed edge for the changing height. Clipping
    /// confines the moving child to its current height until the transition ends.
    pub fn resize_vertically(self, fraction: f32, alignment: Alignment, clip: bool) -> Self {
        Self {
            resize: Some(VerticalResize {
                fraction: if fraction.is_finite() {
                    fraction.clamp(0.0, 1.0)
                } else {
                    0.0
                },
                alignment,
                clip,
            }),
            ..self
        }
    }

    fn alpha(self) -> f64 {
        f64::from(self.alpha.unwrap_or(1.0))
    }

    fn offset(self, height: Px) -> f64 {
        (f64::from(self.vertical_fraction) * f64::from(height.0) + 0.5).floor()
    }

    fn hidden_height(self, height: Px) -> Option<Px> {
        self.resize.map(|resize| {
            Px((f64::from(resize.fraction) * f64::from(height.0) + 0.5).floor() as i32)
        })
    }
}

/// Shows or hides content with the specified effects, retaining it until exit finishes.
#[compost]
pub fn animated_visibility(
    visible: bool,
    content: RenderSlot,
    modifier: Option<Modifier>,
    enter: Option<VisibilityTransition>,
    exit: Option<VisibilityTransition>,
) {
    let enter = enter.unwrap_or_default();
    let exit = exit.unwrap_or_default();
    let mounted = remember(|| visible);
    let extent = remember(|| None::<Px>);
    let opacity = remember(|| 1.0);
    let slide = remember(|| Px::ZERO);
    let animated_height = remember(|| None::<Px>);
    let clipping = remember(|| false);
    let motion = remember(TransitionMotion::default);
    let was_mounted = mounted.get();
    let resize = if visible {
        enter.resize.or(exit.resize)
    } else {
        exit.resize.or(enter.resize)
    };
    let has_resize = enter.resize.is_some() || exit.resize.is_some();
    launch((visible, enter, exit), async move {
        if !visible && !mounted.get() {
            return;
        }
        let starting = visible && !mounted.get();
        let needs_measurement =
            has_resize || enter.vertical_fraction != 0.0 || exit.vertical_fraction != 0.0;
        loop {
            let now = with_frame_time(|now| now).await;
            let height = extent.get();
            if needs_measurement && height.is_none() {
                continue;
            }
            let height = height.unwrap_or(Px::ZERO);
            if starting && !mounted.get() {
                motion.set(TransitionMotion::from_hidden(enter, height));
                mounted.set(true);
            }
            let (sample, height, animating) = motion.with_mut(|motion| {
                motion.advance(visible, if visible { enter } else { exit }, height, now);
                let animating = motion.is_animating();
                if visible && !animating {
                    motion.height = None;
                }
                (motion.sample(), motion.sample_height(), animating)
            });
            opacity.set_if_changed(sample.0);
            slide.set_if_changed(sample.1);
            animated_height.set_if_changed(if visible && !animating { None } else { height });
            clipping.set_if_changed(animating);
            if !animating {
                if !visible {
                    mounted.set(false);
                    extent.set_if_changed(None);
                }
                break;
            }
        }
    });

    if !visible && !was_mounted {
        return;
    }
    let initial = (visible && !was_mounted).then_some(enter);
    let observer =
        Modifier::new().on_layout_coordinates(move |coords: compost_ui::LayoutCoordinates| {
            extent.set_if_changed(Some(coords.local_size.height));
        });
    let mut modifier = modifier.unwrap_or_default();
    if let Some(resize) = resize.filter(|resize| resize.clip) {
        modifier = modifier.push_draw(VisibilityClip {
            clipping,
            initial: initial.is_some() && resize.clip,
        });
    }
    let modifier = modifier
        .push_layout(VisibilityLayout {
            slide,
            height: animated_height,
            resize,
            initial,
        })
        .push_draw(FadeVisibility { opacity, initial });
    if has_resize {
        boxed().modifier(modifier).children(move || {
            boxed()
                .modifier(observer.clone())
                .children_shared(content.clone());
        });
    } else {
        boxed()
            .modifier(modifier.then(observer))
            .children_shared(content);
    }
}

struct TransitionMotion {
    opacity: Scalar,
    slide: Scalar,
    height: Option<Scalar>,
}

impl Default for TransitionMotion {
    fn default() -> Self {
        Self {
            opacity: Scalar::new(1.0),
            slide: Scalar::new(0.0),
            height: None,
        }
    }
}

impl TransitionMotion {
    fn from_hidden(enter: VisibilityTransition, height: Px) -> Self {
        Self {
            opacity: Scalar::new(enter.alpha()),
            slide: Scalar::new(enter.offset(height)),
            height: enter
                .hidden_height(height)
                .map(|height| Scalar::new(f64::from(height.0))),
        }
    }

    fn advance(
        &mut self,
        visible: bool,
        transition: VisibilityTransition,
        height: Px,
        now: compost_ui::time::Instant,
    ) {
        let (alpha, slide) = if visible {
            (1.0, 0.0)
        } else {
            (transition.alpha(), transition.offset(height))
        };
        self.opacity.retarget(alpha, transition.spec(0.01), now);
        self.slide.retarget(slide, transition.spec(1.0), now);
        self.opacity.advance(now);
        self.slide.advance(now);
        let (full, target) = (
            height,
            if visible {
                height
            } else {
                transition.hidden_height(height).unwrap_or(height)
            },
        );
        if self.height.is_some() || target != full {
            let size = self
                .height
                .get_or_insert_with(|| Scalar::new(f64::from(full.0)));
            size.retarget(f64::from(target.0), transition.spec(1.0), now);
            size.advance(now);
        }
    }

    fn sample(&self) -> (f32, Px) {
        (
            self.opacity.value.clamp(0.0, 1.0) as f32,
            Px((self.slide.value + 0.5).floor() as i32),
        )
    }

    fn is_animating(&self) -> bool {
        self.opacity.is_animating()
            || self.slide.is_animating()
            || self.height.as_ref().is_some_and(Scalar::is_animating)
    }

    fn sample_height(&self) -> Option<Px> {
        self.height
            .as_ref()
            .map(|height| Px((height.value + 0.5).floor().max(0.0) as i32))
    }
}

#[derive(Clone, Copy, PartialEq)]
struct VisibilityLayout {
    slide: State<Px>,
    height: State<Option<Px>>,
    resize: Option<VerticalResize>,
    initial: Option<VisibilityTransition>,
}

impl LayoutModifier for VisibilityLayout {
    fn measure(
        &self,
        input: &LayoutModifierInput<'_>,
        child: &mut dyn LayoutModifierChild,
    ) -> Result<LayoutResult, MeasurementError> {
        let parent = input.layout_input.parent_constraint();
        let natural = child.measure(parent.as_ref())?;
        let mut size = natural;
        if self.resize.is_some() {
            let animated = self
                .initial
                .and_then(|enter| enter.hidden_height(natural.height))
                .or_else(|| self.height.get())
                .unwrap_or(natural.height);
            size.height = parent.height().clamp(animated);
        }
        let slide = input.placement(|| {
            self.initial.map_or_else(
                || self.slide.get(),
                |enter| Px(enter.offset(natural.height) as i32),
            )
        });
        let delta = size.height - natural.height;
        let alignment = self
            .resize
            .map_or(Px::ZERO, |resize| match resize.alignment {
                Alignment::TopStart | Alignment::TopCenter | Alignment::TopEnd => Px::ZERO,
                Alignment::CenterStart | Alignment::Center | Alignment::CenterEnd => {
                    Px(((f64::from(delta.0) / 2.0) + 0.5).floor() as i32)
                }
                Alignment::BottomStart | Alignment::BottomCenter | Alignment::BottomEnd => delta,
            });
        child.place(PxPosition::new(Px::ZERO, slide + alignment));
        Ok(LayoutResult::new(size))
    }
}

#[derive(Clone, Copy, PartialEq)]
struct VisibilityClip {
    clipping: State<bool>,
    initial: bool,
}

impl DrawModifierNode for VisibilityClip {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        if self.initial || self.clipping.get() {
            ctx.render_input.metadata_mut().set_clips_children(true);
        }
        content.draw(ctx.render_input);
    }
}

#[derive(Clone, Copy, PartialEq)]
struct FadeVisibility {
    opacity: State<f32>,
    initial: Option<VisibilityTransition>,
}

impl DrawModifierNode for FadeVisibility {
    fn draw(&self, ctx: &mut DrawModifierContext<'_, '_>, content: &mut dyn DrawModifierContent) {
        let opacity = self
            .initial
            .map_or_else(|| self.opacity.get(), |enter| enter.alpha() as f32);
        if opacity < 1.0 {
            ctx.render_input
                .draw_layer(AlphaMask::Uniform(opacity), content);
        } else {
            content.draw(ctx.render_input);
        }
    }
}

#[cfg(test)]
mod tests {
    use compost_foundation::modifier::{ModifierExt as _, SemanticsArgs};
    use compost_ui::{
        Dp,
        testing::{TestProbe, UiTest},
    };

    use crate::animation::test_instant as at;

    use super::*;

    #[test]
    fn visibility_uses_independent_float_and_pixel_spring_thresholds() {
        let transition = VisibilityTransition::fade().slide_vertically(1.0);
        let mut motion = TransitionMotion::from_hidden(transition, Px(100));
        assert_eq!(motion.sample(), (0.0, Px(100)));
        motion.advance(true, transition, Px(100), at(0));
        motion.advance(true, transition, Px(100), at(100_000_000));
        let (alpha, offset) = motion.sample();
        assert!((alpha - 0.59399415).abs() < 0.000001);
        assert_eq!(offset, Px(41));
        motion.advance(true, transition, Px(100), at(400_000_000));
        assert_eq!(motion.sample(), (1.0, Px::ZERO));
        assert!(!motion.is_animating());
    }

    #[test]
    fn visibility_reverses_from_the_current_alpha_and_pixel_offset() {
        let transition = VisibilityTransition::fade().slide_vertically(1.0);
        let mut motion = TransitionMotion::default();
        motion.advance(false, transition, Px(100), at(0));
        motion.advance(false, transition, Px(100), at(80_000_000));
        let before = motion.sample();
        motion.advance(true, transition, Px(100), at(80_000_000));
        assert_eq!(motion.sample(), before);
        motion.advance(true, transition, Px(100), at(96_000_000));
        let after = motion.sample();
        assert!(after.0 < before.0);
        assert!(after.1 > before.1);
    }

    #[compost]
    fn sliding_child(probe: TestProbe<Option<State<bool>>>) {
        let visible = remember(|| true);
        probe.set(Some(visible));
        boxed()
            .modifier(Modifier::new().fill_max_size())
            .children(move || {
                let transition = VisibilityTransition::fade().slide_vertically(1.0);
                animated_visibility(visible.get(), || {
                    crate::spacer::spacer().modifier(
                        Modifier::new()
                            .size(Dp(90.0), Dp(40.0))
                            .semantics(SemanticsArgs {
                                label: Some("sliding child".into()),
                                merge_descendants: true,
                                ..Default::default()
                            }),
                    );
                })
                .modifier(Modifier::new().align(crate::alignment::Alignment::BottomCenter))
                .enter(transition)
                .exit(transition);
            });
    }

    #[test]
    fn visibility_child_slides_at_full_size_and_unmounts_only_after_exit() {
        let probe = TestProbe::new(None);
        let mut ui = UiTest::new()
            .viewport(240, 100)
            .content(|| sliding_child(probe.clone()));
        ui.frame();
        let visible = probe.get().expect("visibility controller");
        let (_, child) = ui.accessibility_node("sliding child");
        assert_eq!(child.bounds().expect("initial child bounds").y0, 60.0);

        ui.run(|| visible.set(false));
        ui.frames(7);
        let (_, child) = ui.accessibility_node("sliding child");
        let bounds = child.bounds().expect("exiting child bounds");
        assert!(bounds.y0 > 60.0 && bounds.y0 < 100.0);
        assert_eq!(bounds.width(), 90.0);

        ui.frames(30);
        assert!(
            !ui.inspect_accessibility()
                .expect("accessibility after exit")
                .reading_order()
                .any(|(_, node)| node.label() == Some("sliding child"))
        );
    }
}
