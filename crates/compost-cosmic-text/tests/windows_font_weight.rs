#![cfg(windows)]

use cosmic_text::{fontdb, Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight};

#[test]
fn segoe_ui_resolves_medium_and_black_weights_to_their_windows_faces() {
    let fonts = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap()).join("Fonts");
    let mut db = fontdb::Database::new();
    for file in ["segoeui.ttf", "seguisb.ttf", "segoeuib.ttf", "seguibl.ttf"] {
        db.load_font_file(fonts.join(file)).unwrap();
    }
    let mut system = FontSystem::new_with_locale_and_db("en-US".into(), db);
    for (requested, expected) in [(400, 400), (499, 400), (500, 600), (501, 600), (600, 600), (900, 900)] {
        let mut buffer = Buffer::new(&mut system, Metrics::new(21.0, 30.0));
        let attrs = Attrs::new()
            .family(Family::Name("Segoe UI"))
            .weight(Weight(requested));
        buffer.set_text("Pokémon", &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut system, false);
        let glyphs = buffer.layout_runs().next().unwrap().glyphs;
        assert!(!glyphs.is_empty());
        for glyph in glyphs {
            assert_eq!(system.db().face(glyph.font_id).unwrap().weight.0, expected);
        }
    }
}
