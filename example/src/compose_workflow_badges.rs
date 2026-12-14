use std::borrow::Cow;

use compost_components::{
    alignment::{Alignment, CrossAxisAlignment},
    boxed::boxed,
    canvas::{CanvasPaint, DrawScope, canvas},
    column::column,
    flow_row::flow_row,
    fonts::{Font, Fonts},
    image::image,
    md3::{
        text::{TextLineHeightTrim, TextOverflow, text},
        theme::{MaterialTheme, TextStyle},
    },
    modifier::ModifierExt as _,
    row::row,
};
use compost_foundation::{
    modifier::ModifierExt as _,
    shape_def::{RoundedCorner, Shape},
};
use compost_ui::{Asset, Color, Dp, Modifier, compost, use_context};

use super::images;

pub(crate) const PILL_FONTS: Fonts = Fonts(&[
    Font {
        asset: Asset::embedded(
            "halp/fonts/BarlowSemiCondensed-Medium.ttf",
            include_bytes!("../assets/halp/fonts/BarlowSemiCondensed-Medium.ttf"),
        ),
        family: "Barlow Semi Condensed",
        fallback: &[],
        coverage: &[],
    },
    Font {
        asset: Asset::embedded(
            "halp/fonts/BarlowSemiCondensed-SemiBold.ttf",
            include_bytes!("../assets/halp/fonts/BarlowSemiCondensed-SemiBold.ttf"),
        ),
        family: "Barlow Semi Condensed",
        fallback: &[],
        coverage: &[],
    },
]);

pub(super) fn rounded(dp: f64) -> Shape {
    let c = RoundedCorner::manual(Dp(dp), 2.0);
    Shape::RoundedRectangle {
        top_left: c,
        top_right: c,
        bottom_left: c,
        bottom_right: c,
    }
}

pub(super) fn type_color(kind: &str) -> Color {
    match kind {
        "Normal" => super::srgb(0x88, 0x88, 0x88),
        "Grass" => super::srgb(0x2D, 0xAE, 0x0E),
        "Fire" => super::srgb(0xEF, 0x4E, 0x16),
        "Water" => super::srgb(0x19, 0x80, 0xEE),
        "Electric" => super::srgb(0xF0, 0xCC, 0x00),
        "Bug" => super::srgb(0x8D, 0x93, 0x0F),
        "Flying" => super::srgb(0x84, 0xB9, 0xEF),
        "Rock" => super::srgb(0xAA, 0xA7, 0x77),
        "Poison" => super::srgb(0x85, 0x35, 0xBF),
        "Ground" => super::srgb(0x97, 0x64, 0x22),
        "Ice" => super::srgb(0x29, 0xCA, 0xEE),
        "Fighting" => super::srgb(0xEE, 0x92, 0x00),
        "Psychic" => super::srgb(0xEE, 0x52, 0x6F),
        "Ghost" => super::srgb(0x5B, 0x33, 0x5F),
        "Dragon" => super::srgb(0x42, 0x51, 0xC3),
        "Dark" => super::srgb(0x3C, 0x36, 0x35),
        "Steel" => super::srgb(0x59, 0x9E, 0xC2),
        "Fairy" => super::srgb(0xEF, 0xA2, 0xEE),
        _ => Color::TRANSPARENT,
    }
}

pub(super) const TYPES: [&str; 18] = [
    "Normal", "Fire", "Water", "Electric", "Grass", "Ice", "Fighting", "Poison", "Ground",
    "Flying", "Psychic", "Bug", "Rock", "Ghost", "Dragon", "Dark", "Steel", "Fairy",
];
const MATCHUPS: [[f32; 18]; 18] = [
    [
        1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0, 1.0, 1.0, 0.5, 1.0,
    ],
    [
        1.0, 0.5, 0.5, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 2.0, 1.0,
    ],
    [
        1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0, 1.0,
    ],
    [
        1.0, 1.0, 2.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0,
    ],
    [
        1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 1.0, 0.5, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 0.5, 1.0,
    ],
    [
        1.0, 0.5, 0.5, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0,
    ],
    [
        2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 0.5, 0.5, 0.5, 2.0, 0.0, 1.0, 2.0, 2.0, 0.5,
    ],
    [
        1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 0.0, 2.0,
    ],
    [
        1.0, 2.0, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.0, 1.0, 0.5, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0,
    ],
    [
        1.0, 1.0, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 0.5, 1.0,
    ],
    [
        1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 0.0, 0.5, 1.0,
    ],
    [
        1.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.5, 0.5, 1.0, 0.5, 2.0, 1.0, 1.0, 0.5, 1.0, 2.0, 0.5, 0.5,
    ],
    [
        1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0,
    ],
    [
        0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0,
    ],
    [
        1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.0,
    ],
    [
        1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 0.5,
    ],
    [
        1.0, 0.5, 0.5, 0.5, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 0.5, 2.0,
    ],
    [
        1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 0.5, 1.0,
    ],
];

pub(super) fn defensive_matchups(affinity: &str) -> [Vec<&'static str>; 5] {
    let defenders: Vec<_> = affinity
        .split('/')
        .filter_map(|name| TYPES.iter().position(|&t| name == t))
        .collect();
    let mut groups = std::array::from_fn(|_| Vec::new());
    for (attacker, row) in TYPES.iter().zip(MATCHUPS) {
        let factor = defenders.iter().map(|&index| row[index]).product::<f32>();
        if let Some(bucket) = [4., 2., 0.5, 0.25, 0.]
            .iter()
            .position(|&value| value == factor)
        {
            groups[bucket].push(*attacker);
        }
    }
    groups
}

fn pill_style(base: TextStyle, size: Dp) -> TextStyle {
    TextStyle {
        font_family: Some("Barlow Semi Condensed"),
        font_weight: 600,
        font_size: size,
        line_height: Some(size),
        ..base
    }
}

#[compost]
pub(super) fn type_icon(
    #[prop(into)] kind: String,
    size: Option<Dp>,
    shape: Option<Shape>,
    modifier: Option<Modifier>,
) {
    let size = size.unwrap_or(Dp(16.0));
    let art = images::type_icon(&kind);
    let shape = shape.unwrap_or_else(|| rounded(5.0));
    let modifier = modifier.unwrap_or_default().size(size, size);
    let clipped = if shape == Shape::RECTANGLE {
        modifier.clip_to_bounds()
    } else {
        modifier.clip_shape(shape)
    };
    boxed()
        .modifier(clipped.background(type_color(&kind)))
        .alignment(Alignment::Center)
        .children(move || {
            if let Some(art) = art {
                image()
                    .painter(art)
                    .modifier(Modifier::new().fill_max_size().semantics(
                        compost_foundation::modifier::SemanticsArgs {
                            label: Some(kind.clone()),
                            role: Some(compost_ui::accesskit::Role::Image),
                            ..Default::default()
                        },
                    ));
            }
        });
}

#[compost]
pub(super) fn type_icon_group(
    #[prop(into)] affinity: String,
    size: Option<Dp>,
    vertical: Option<bool>,
    modifier: Option<Modifier>,
) {
    let size = size.unwrap_or(Dp(16.0));
    let modifier = modifier.unwrap_or_default().clip_shape(rounded(5.0));
    let icons = compost_ui::RenderSlot::new(move || {
        for kind in affinity.split('/').filter(|kind| !kind.is_empty()) {
            type_icon(kind).size(size).shape(Shape::RECTANGLE);
        }
    });
    if vertical.unwrap_or(false) {
        column().modifier(modifier).children_shared(icons);
    } else {
        row().modifier(modifier).children_shared(icons);
    }
}

#[compost]
pub(super) fn type_badges(#[prop(into)] affinity: String) {
    flow_row()
        .item_spacing(Dp(4.0))
        .line_spacing(Dp(4.0))
        .children(move || {
            for kind in affinity.split('/').filter(|kind| !kind.is_empty()) {
                type_badge(kind.to_owned());
            }
        });
}

#[compost]
pub(super) fn type_badge(
    #[prop(into)] kind: String,
    height: Option<Dp>,
    modifier: Option<Modifier>,
) {
    let style = pill_style(
        use_context::<MaterialTheme>()
            .unwrap()
            .get()
            .typography
            .label_small,
        Dp(10.0),
    );
    let height = height.unwrap_or(Dp(18.0));
    let label = kind.to_uppercase();
    let art = images::type_icon(&kind);
    row()
        .modifier(
            modifier
                .unwrap_or_default()
                .height(height)
                .clip_shape(rounded(4.0))
                .background(type_color(&kind)),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if let Some(art) = art {
                image()
                    .painter(art)
                    .modifier(Modifier::new().fill_max_height().aspect_ratio(1.0));
            }
            boxed()
                .modifier(
                    Modifier::new()
                        .fill_max_height()
                        .padding(compost_ui::Insets::new(
                            Dp(2.0),
                            Dp::ZERO,
                            Dp(6.0),
                            Dp::ZERO,
                        )),
                )
                .alignment(Alignment::Center)
                .children({
                    let label = label.clone();
                    move || {
                        text(label.clone())
                            .color(Color::WHITE)
                            .style(style)
                            .line_height_trim(TextLineHeightTrim::Both);
                    }
                });
        });
}

pub(super) const ABOMASNOW_OTHER_MOVES: &[&str] = &[
    "Body Slam",
    "Double-Edge",
    "Endure",
    "Facade",
    "Giga Impact",
    "Growth",
    "Helping Hand",
    "Substitute",
    "Swagger",
    "Swords Dance",
    "Weather Ball",
    "Chilling Water",
    "Water Pulse",
    "Bullet Seed",
    "Grass Knot",
    "Grassy Glide",
    "Ingrain",
    "Leech Seed",
    "Seed Bomb",
    "Solar Beam",
    "Trailblaze",
    "Avalanche",
    "Frost Breath",
    "Ice Hammer",
    "Ice Punch",
    "Ice Spinner",
    "Icy Wind",
    "Sheer Cold",
    "Snowscape",
    "Body Press",
    "Brick Break",
    "Focus Blast",
    "Focus Punch",
    "Low Kick",
    "Bulldoze",
    "Earthquake",
    "Stomping Tantrum",
    "Rest",
    "Rock Slide",
    "Curse",
    "Shadow Ball",
    "Outrage",
    "Hard Press",
    "Iron Tail",
];

#[compost]
pub(super) fn category_pill(
    #[prop(into)] damage_class: String,
    height: Option<Dp>,
    modifier: Option<Modifier>,
) {
    let damage_class = damage_class.to_lowercase();
    let color = match damage_class.as_str() {
        "physical" => super::srgb(0xc2, 0x3a, 0x2b),
        "special" => super::srgb(0x4b, 0x6f, 0xb0),
        "status" => super::srgb(0x6e, 0x6e, 0x6e),
        _ => return,
    };
    let style = pill_style(
        use_context::<MaterialTheme>()
            .unwrap()
            .get()
            .typography
            .label_small,
        Dp(10.0),
    );
    let height = height.unwrap_or(Dp(18.0));
    let icon_size = Dp(height.0 * 0.7);
    row()
        .modifier(
            modifier
                .unwrap_or_default()
                .height(height)
                .clip_shape(rounded(4.0))
                .background(color)
                .padding(compost_ui::Insets::new(
                    Dp(4.0),
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp::ZERO,
                )),
        )
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            category_icon(damage_class.clone()).size(icon_size);
            let label = damage_class.to_uppercase();
            boxed()
                .alignment(Alignment::Center)
                .modifier(
                    Modifier::new()
                        .fill_max_height()
                        .padding(compost_ui::Insets::new(
                            Dp(2.0),
                            Dp::ZERO,
                            Dp(6.0),
                            Dp::ZERO,
                        )),
                )
                .children(move || {
                    text(label.clone())
                        .style(style)
                        .color(Color::WHITE)
                        .line_height_trim(TextLineHeightTrim::Both);
                });
        });
}

#[compost]
fn category_icon(
    #[prop(into)] damage_class: String,
    size: Option<Dp>,
    modifier: Option<Modifier>,
    tint: Option<Color>,
) {
    let damage_class = damage_class.to_lowercase();
    if !matches!(damage_class.as_str(), "physical" | "special" | "status") {
        return;
    }
    let size = size.unwrap_or(Dp(14.0));
    let tint = tint.unwrap_or(Color::WHITE);
    canvas(move |scope: DrawScope| {
        let w = scope.width.min(scope.height);
        let center = [w * 0.5; 2];
        match damage_class.as_str() {
            "physical" => {
                let vertices: [[f32; 2]; 16] = std::array::from_fn(|i| {
                    let r = f64::from(w * if i % 2 == 0 { 0.5 } else { 0.2 });
                    let angle = std::f64::consts::PI * i as f64 / 8.0 - std::f64::consts::FRAC_PI_2;
                    [
                        center[0] + (r * angle.cos()) as f32,
                        center[1] + (r * angle.sin()) as f32,
                    ]
                });
                scope.draw_polygon(&vertices, tint);
            }
            "special" => {
                let stroke = CanvasPaint::stroke(tint, w * 0.11);
                scope.draw_circle(center, w * 0.46, stroke);
                scope.draw_circle(center, w * 0.27, stroke);
                scope.draw_circle(center, w * 0.08, tint);
            }
            _ => {
                let r = w * 0.46;
                let half = r * 0.5;
                scope.draw_circle(center, r, tint);
                scope.draw_arc(
                    [center[0] - r, center[1] - r],
                    [2.0 * r; 2],
                    -90.0,
                    180.0,
                    true,
                    CanvasPaint::clear(),
                );
                scope.draw_circle([center[0], center[1] - half], half, tint);
                scope.draw_circle([center[0], center[1] + half], half, CanvasPaint::clear());
                let width = w * 0.08;
                scope.draw_circle(center, r - width * 0.5, CanvasPaint::stroke(tint, width));
            }
        }
    })
    .modifier(modifier.unwrap_or_default().size(size, size));
}

#[compost]
pub(super) fn move_pill(
    #[prop(into)] label: Cow<'static, str>,
    #[prop(into)] kind: Cow<'static, str>,
    #[prop(into)] category: Cow<'static, str>,
    stretch: Option<bool>,
    height: Option<Dp>,
    show_type: Option<bool>,
    modifier: Option<Modifier>,
) {
    let stretch = stretch.unwrap_or(false);
    let height = height.unwrap_or(Dp(20.0));
    let show_type = show_type.unwrap_or(true);
    let theme = use_context::<MaterialTheme>().unwrap().get();
    let style = pill_style(theme.typography.label_small, Dp(height.0 * 0.55));
    let background = if kind.is_empty() {
        theme.color_scheme.surface_variant
    } else {
        type_color(&kind)
    };
    let m = modifier.unwrap_or_default().height(height);
    row()
        .modifier(m.clip_shape(rounded(6.0)).background(background))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            if show_type && let Some(art) = images::type_icon(&kind) {
                image()
                    .painter(art)
                    .modifier(Modifier::new().fill_max_height().aspect_ratio(1.0));
            }
            let m = if stretch {
                Modifier::new().weight(1.0)
            } else {
                Modifier::new()
            };
            boxed()
                .modifier(m.fill_max_height().padding(compost_ui::Insets::new(
                    Dp(if show_type { 2.0 } else { 4.0 }),
                    Dp::ZERO,
                    Dp(4.0),
                    Dp::ZERO,
                )))
                .alignment(if stretch {
                    Alignment::CenterStart
                } else {
                    Alignment::Center
                })
                .children({
                    let label = label.clone();
                    move || {
                        text(label.as_ref())
                            .max_lines(1)
                            .overflow(TextOverflow::Ellipsis)
                            .line_height_trim(TextLineHeightTrim::Both)
                            .style(style)
                            .color(Color::WHITE);
                    }
                });
            category_icon(category.as_ref())
                .size(Dp(height.0 * 0.62))
                .modifier(Modifier::new().padding(compost_ui::Insets::new(
                    Dp::ZERO,
                    Dp::ZERO,
                    Dp(5.0),
                    Dp::ZERO,
                )));
        });
}
