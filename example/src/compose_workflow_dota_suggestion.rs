use compost_components::{
    alignment::{Alignment, CrossAxisAlignment},
    boxed::boxed,
    canvas::{CanvasBitmap, DrawScope, draw_behind},
    column::column,
    md3::{
        modifier::ModifierExt as _,
        ripple_state::RippleState,
        text::{TextAlign, text},
    },
    modifier::{Brush, ModifierExt as _, elevation_shadow},
    row::row,
    spacer::spacer,
};
use compost_foundation::{
    modifier::{ClickableArgs, InteractionState, ModifierExt as _},
    shape_def::{RoundedCorner, Shape},
};
use compost_ui::{CallbackWith, Color, Dp, Insets, Modifier, compost, remember, remember_with_key};

use super::{MaterialTheme, images, material_click_args, srgb};

const PORTRAIT_RATIO: f32 = 16.0 / 9.0;

fn rounded(radius: f64) -> Shape {
    let corner = RoundedCorner::manual(Dp(radius), 2.0);
    Shape::RoundedRectangle {
        top_left: corner,
        top_right: corner,
        bottom_right: corner,
        bottom_left: corner,
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct SuggestedFacet {
    pub(super) name: Option<&'static str>,
    pub(super) slot: usize,
    pub(super) color_name: Option<&'static str>,
}

fn facet_color(name: Option<&str>, secondary: Color) -> Color {
    let color = match name {
        Some("Blue") => srgb(0, 0, 255),
        Some("Gray") => srgb(204, 204, 204),
        Some("Green") => srgb(0, 255, 0),
        Some("Purple") => srgb(255, 0, 255),
        Some("Red") => srgb(255, 0, 0),
        Some("Yellow") => srgb(255, 255, 0),
        _ => secondary,
    };
    let color = modify_hsb(color, |hsb| hsb[1] *= 0.5);
    modify_hsb(color, |hsb| hsb[2] = 0.8)
}

fn modify_hsb(color: Color, transform: impl FnOnce(&mut [f32; 3])) -> Color {
    let [red, green, blue, alpha] = color.to_srgba8();
    let [red, green, blue] = [red, green, blue].map(f32::from);
    let max = red.max(green).max(blue);
    let delta = max - red.min(green).min(blue);
    let mut hue = 0.0;
    if delta != 0.0 {
        let red_distance = (max - red) / delta;
        let green_distance = (max - green) / delta;
        let blue_distance = (max - blue) / delta;
        hue = if red == max {
            blue_distance - green_distance
        } else if green == max {
            2.0 + red_distance - blue_distance
        } else {
            4.0 + green_distance - red_distance
        } / 6.0;
    }
    if hue < 0.0 {
        hue += 1.0;
    }
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    let mut hsb = [hue, saturation, max / 255.0];
    transform(&mut hsb);
    let [hue, saturation, brightness] = hsb;
    let saturation = saturation.clamp(0.0, 1.0);
    let brightness = brightness.clamp(0.0, 1.0);
    let sector = (hue - hue.floor()) * 6.0;
    let fraction = sector - sector.floor();
    let p = brightness * (1.0 - saturation);
    let q = brightness * (1.0 - saturation * fraction);
    let t = brightness * (1.0 - saturation * (1.0 - fraction));
    let rgb = match sector as i32 {
        0 => [brightness, t, p],
        1 => [q, brightness, p],
        2 => [p, brightness, t],
        3 => [p, q, brightness],
        4 => [t, p, brightness],
        _ => [brightness, p, q],
    };
    let [red, green, blue] = rgb.map(|channel| (channel * 255.0 + 0.5) as u8);
    Color::from_srgba8(red, green, blue, alpha)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct LaneMatchup {
    pub(super) target: &'static str,
    pub(super) with: bool,
    pub(super) win_rate: f64,
}

#[derive(Clone, PartialEq)]
pub(super) struct PickSuggestion {
    pub(super) hero: &'static str,
    pub(super) facet: Option<SuggestedFacet>,
    pub(super) empirical_win_rate: Option<f64>,
    pub(super) confidence: f64,
    pub(super) reason: String,
    pub(super) lane_matchups: &'static [LaneMatchup],
}

#[compost]
pub(super) fn suggestion_card(
    rank: usize,
    suggestion: PickSuggestion,
    on_hero_click: CallbackWith<&'static str>,
    glow_color: Option<Color>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let theme = material.get();
    let hero = suggestion.hero;
    let portrait = remember_with_key(hero, move || {
        images::horizontal(hero).and_then(|bytes| CanvasBitmap::from_png(bytes).ok())
    });
    let facet_ink = facet_color(
        suggestion.facet.and_then(|facet| facet.color_name),
        theme.color_scheme.secondary,
    );
    let hue = glow_color.unwrap_or(facet_ink);
    let tint = hue.with_alpha(0.9);
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    let navigate = on_hero_click.clone();
    row()
        .item_spacing(Dp(12.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .modifier(
            Modifier::new()
                .fill_max_width()
                .min_intrinsic_height()
                .background(Brush::linear_gradient(
                    [0.0, 0.0],
                    [250.0, 80.0],
                    [
                        (0.0, hue.with_alpha(0.09)),
                        (0.2, hue.with_alpha(0.09)),
                        (0.2, hue.with_alpha(0.06)),
                        (0.4, hue.with_alpha(0.06)),
                        (0.4, hue.with_alpha(0.02)),
                        (0.6, hue.with_alpha(0.02)),
                        (0.6, Color::TRANSPARENT),
                        (1.0, Color::TRANSPARENT),
                    ],
                ))
                .clickable(ClickableArgs {
                    enabled: portrait.with(Option::is_some),
                    ..material_click_args(
                        compost_ui::Callback::new({
                            let navigate = navigate.clone();
                            move || navigate.call(hero)
                        }),
                        interaction,
                        ripple,
                    )
                })
                .ripple_indication(interaction, ripple, srgb(0xbf, 0x1f, 0x1f))
                .hoverable(interaction, true)
                .padding(Insets::new(Dp(8.0), Dp(16.0), Dp(16.0), Dp(16.0))),
        )
        .children({
            let suggestion = suggestion.clone();
            let navigate = on_hero_click.clone();
            move || {
                column()
                    .modifier(
                        Modifier::new()
                            .width(Dp(24.0))
                            .align(Alignment::Center)
                            .offset(Dp::ZERO, Dp(-2.0)),
                    )
                    .children(move || {
                        text(rank.to_string())
                            .style(theme.typography.title_medium)
                            .modifier(Modifier::new().align(Alignment::CenterEnd));
                    });
                let portrait_frame = elevation_shadow(
                    Modifier::new()
                        .fill_max_height()
                        .aspect_ratio(PORTRAIT_RATIO),
                    Dp(16.0),
                    rounded(16.0),
                    tint,
                    tint,
                    true,
                )
                .border_with_shape(Dp(1.0), hue.with_alpha(0.55), rounded(4.0))
                .clip_shape(rounded(4.0));
                boxed().modifier(match portrait.get() {
                    Some(bitmap) => draw_behind(portrait_frame, move |scope: DrawScope| {
                        scope.draw_image(
                            &bitmap,
                            [0.0, 0.0],
                            [scope.width.trunc(), scope.height.trunc()],
                        );
                    }),
                    None => portrait_frame,
                });
                column().children(move || {
                    text(hero).style(theme.typography.title_medium);
                    if let Some(facet) = suggestion.facet {
                        let label = facet
                            .name
                            .map_or_else(|| format!("Facet {}", facet.slot), str::to_owned);
                        text(label)
                            .style(theme.typography.body_small)
                            .color(facet_ink);
                    }
                });
                spacer().modifier(Modifier::new().width(Dp(16.0)));
                lane_matchup_section(suggestion.lane_matchups.to_vec(), navigate.clone());
                spacer().modifier(Modifier::new().weight(1.0));
                column().item_spacing(Dp(4.0)).children({
                    let reason = suggestion.reason.clone();
                    move || {
                        let win_rate = suggestion.empirical_win_rate.unwrap_or(0.0) * 100.0;
                        text(format!("{win_rate:.1}%"))
                            .modifier(Modifier::new().align(Alignment::CenterEnd))
                            .color(if suggestion.confidence < 0.5 {
                                theme.color_scheme.error
                            } else {
                                srgb(0x18, 0xb8, 0x1f)
                            })
                            .style(theme.typography.title_small);
                        text(reason.clone())
                            .modifier(Modifier::new().align(Alignment::CenterEnd))
                            .color(theme.color_scheme.on_surface_variant)
                            .style(theme.typography.body_medium);
                    }
                });
            }
        });
}

fn indicator_text(win_rate: f64) -> &'static str {
    if win_rate >= 0.60 {
        "↑↑↑"
    } else if win_rate >= 0.55 {
        "↑↑"
    } else if win_rate >= 0.53 {
        "↑"
    } else if win_rate <= 0.40 {
        "↓↓↓"
    } else if win_rate <= 0.45 {
        "↓↓"
    } else if win_rate <= 0.47 {
        "↓"
    } else {
        ""
    }
}

fn indicator_color(win_rate: f64, muted: Color) -> Color {
    if win_rate >= 0.60 {
        srgb(0x18, 0xb8, 0x1f)
    } else if win_rate >= 0.55 {
        srgb(0x90, 0xee, 0x90)
    } else if win_rate >= 0.53 {
        srgb(0xae, 0xd5, 0x81)
    } else if win_rate <= 0.40 {
        srgb(0xe5, 0x73, 0x73)
    } else if win_rate <= 0.45 {
        srgb(0xff, 0xb7, 0x4d)
    } else {
        muted
    }
}

#[compost]
fn lane_matchup_section(entries: Vec<LaneMatchup>, on_hero_click: CallbackWith<&'static str>) {
    let (allies, opponents): (Vec<_>, Vec<_>) = entries
        .into_iter()
        .filter(|entry| !indicator_text(entry.win_rate).is_empty())
        .partition(|entry| entry.with);
    if allies.is_empty() && opponents.is_empty() {
        return;
    }
    row()
        .modifier(Modifier::new().min_intrinsic_height())
        .item_spacing(Dp(8.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if !allies.is_empty() {
                lane_matchup_group(allies.clone(), true, on_hero_click.clone());
            }
            if !allies.is_empty() && !opponents.is_empty() {
                spacer().modifier(Modifier::new().width(Dp(4.0)));
            }
            if !opponents.is_empty() {
                lane_matchup_group(opponents.clone(), false, on_hero_click.clone());
            }
        });
}

#[compost]
fn lane_matchup_group(
    entries: Vec<LaneMatchup>,
    ally: bool,
    on_hero_click: CallbackWith<&'static str>,
) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    boxed()
        .modifier(Modifier::new().fill_max_height())
        .alignment(Alignment::Center)
        .children(move || {
            let entries = entries.clone();
            let navigate = on_hero_click.clone();
            row()
                .item_spacing(Dp(6.0))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .children(move || {
                    if !ally {
                        let theme = material.get();
                        text("vs")
                            .style(theme.typography.label_small)
                            .color(theme.color_scheme.on_surface_variant);
                    }
                    let entries = entries.clone();
                    let navigate = navigate.clone();
                    column()
                        .item_spacing(Dp(4.0))
                        .cross_axis_alignment(if ally {
                            CrossAxisAlignment::End
                        } else {
                            CrossAxisAlignment::Start
                        })
                        .children(move || {
                            for &entry in &entries {
                                lane_matchup_indicator(entry, navigate.clone());
                            }
                        });
                });
        });
}

#[compost]
fn lane_matchup_indicator(entry: LaneMatchup, on_hero_click: CallbackWith<&'static str>) {
    let material = compost_ui::use_context::<MaterialTheme>().expect("Dota Material theme");
    let theme = material.get();
    let ink = indicator_color(entry.win_rate, theme.color_scheme.on_surface_variant);
    let arrows = indicator_text(entry.win_rate);
    if arrows.is_empty() {
        return;
    }
    let shape = rounded(2.0);
    let portrait = remember_with_key(entry.target, move || {
        images::horizontal(entry.target).and_then(|bytes| CanvasBitmap::from_png(bytes).ok())
    });
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    row()
        .modifier(Modifier::new().padding(Insets::new(Dp::ZERO, Dp(2.0), Dp::ZERO, Dp::ZERO)))
        .item_spacing(Dp(4.0))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if entry.with {
                text(arrows)
                    .style(theme.typography.body_small)
                    .color(ink)
                    .text_align(TextAlign::End);
            }
            let navigate = on_hero_click.clone();
            let frame = Modifier::new()
                .size(Dp(32.0), Dp(18.0))
                .clip_shape(shape)
                .border_with_shape(Dp(0.5), theme.color_scheme.outline, shape)
                .clickable(ClickableArgs {
                    ..material_click_args(
                        compost_ui::Callback::new(move || navigate.call(entry.target)),
                        interaction,
                        ripple,
                    )
                })
                .ripple_indication(interaction, ripple, theme.color_scheme.on_surface);
            boxed().modifier(match portrait.get() {
                Some(bitmap) => draw_behind(frame, move |scope: DrawScope| {
                    scope.draw_image(
                        &bitmap,
                        [0.0, 0.0],
                        [scope.width.trunc(), scope.height.trunc()],
                    );
                }),
                None => frame,
            });
            if !entry.with {
                text(arrows)
                    .style(theme.typography.body_small)
                    .color(ink)
                    .text_align(TextAlign::Start);
            }
        });
}
