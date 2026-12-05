use compost_components::md3::{
    surface::surface,
    text::text,
    theme::{MaterialTheme, material_theme},
};
use compost_foundation::modifier::ModifierExt as _;
use compost_ui::{Modifier, compost};

#[compost]
pub fn app() {
    material_theme()
        .theme(|| MaterialTheme::default())
        .child(|| {
            surface()
                .modifier(Modifier::new().fill_max_size())
                .child(|| {
                    text("Hello Compost!");
                });
        });
}
