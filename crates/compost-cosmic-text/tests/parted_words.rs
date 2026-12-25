use cosmic_text::{fontdb, Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Wrap};

/// The lines of `text` where there is room for `width`.
fn lines(text: &str, width: impl Fn(&dyn Fn(&str) -> f32) -> f32) -> Vec<String> {
    let mut db = fontdb::Database::new();
    let font = concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/Inter-Regular.ttf");
    db.load_font_data(std::fs::read(font).unwrap());
    let fonts = std::cell::RefCell::new(FontSystem::new_with_locale_and_db("en-US".into(), db));
    let laid = |text: &str, width: Option<f32>| {
        let mut fonts = fonts.borrow_mut();
        let mut buffer = Buffer::new(&mut fonts, Metrics::new(100.0, 120.0));
        let mut buffer = buffer.borrow_with(&mut fonts);
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(width, None);
        let attrs = Attrs::new().family(Family::Name("Inter"));
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(true);
        (buffer.layout_runs())
            .map(|run| {
                let (first, last) = (&run.glyphs[0], &run.glyphs[run.glyphs.len() - 1]);
                (text[first.start..last.end].trim_end().to_owned(), run.line_w)
            })
            .collect::<Vec<_>>()
    };
    let room = width(&|text| laid(text, None)[0].1);
    (laid(text, Some(room)).into_iter())
        .map(|(line, _)| line)
        .collect()
}

/// A dot holds on to the word before the space, but a space with no room left lets go of it.
#[test]
fn a_space_that_hangs_over_the_edge_ends_the_line() {
    let text = "one and .s";
    let hanging = lines(text, |of| of("one and") + 1.0);
    assert_eq!(hanging, ["one and", ".s"]);
    let held = lines(text, |of| of("one and .") - 1.0);
    assert_eq!(held, ["one", "and .s"]);
}

/// A word wider than any line begins on the line it is reached on, if two letters of it fit there.
#[test]
fn a_word_too_long_for_a_line_is_parted_where_it_stands() {
    let text = "a wwwwwwww b";
    let parted = lines(text, |of| of("a www") + 1.0);
    assert_eq!(parted, ["a www", "wwww", "w b"]);
    let whole = lines(text, |of| of("a w") + 1.0);
    assert_eq!(whole[0], "a");
}
