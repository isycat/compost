use cosmic_text::{fontdb, Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Wrap};

fn ends(text: &str, wrap: Wrap, width: Option<f32>) -> Vec<(usize, f32)> {
    let fonts = concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/");
    let mut db = fontdb::Database::new();
    db.load_font_data(std::fs::read(format!("{fonts}Inter-Regular.ttf")).unwrap());
    let mut font_system = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let mut buffer = Buffer::new(&mut font_system, Metrics::new(100.0, 120.0));
    let mut buffer = buffer.borrow_with(&mut font_system);
    buffer.set_wrap(wrap);
    buffer.set_size(width, None);
    let attrs = Attrs::new().family(Family::Name("Inter"));
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(true);
    (buffer.layout_runs())
        .map(|run| (run.line_i, run.line_w))
        .collect()
}

/// A line may break after a hyphen, but where it does not the letters on either side are one run to the font.
#[test]
fn letters_kern_across_a_place_a_line_may_break() {
    let alone = |text: &str| ends(text, Wrap::Word, None)[0].1;
    let apart = alone("T");
    let together = alone("a-T") - alone("a-");
    assert!(together < apart - 0.5, "{together} is no less than {apart}");
}

/// Such a place still breaks where there is no room.
#[test]
fn a_line_still_breaks_after_a_slash() {
    let lines = ends("aaaa/aaaa", Wrap::Word, Some(330.0));
    assert_eq!(lines.len(), 2);
}
