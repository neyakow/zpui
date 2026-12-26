//! Interaction geometry tests over real shaped text.
//!
//! All correctness-critical assertions run against layouts produced by
//! `TextEngine` with the embedded OFL fonts (Noto Sans, Noto Sans Arabic,
//! Zen Maru Gothic); no simplified character-width mocks are used. See
//! ADR-0027 for the documented approximations these tests pin down.

use unicode_segmentation::UnicodeSegmentation;
use zpui_core::geometry::Point;
use zpui_input::{Event, Key, Modifiers, NamedKey, PointerButton};
use zpui_text::{
    CaretAffinity, FontDatabase, FontFamily, Selection, SelectionDirection, TextEngine, TextLayout,
    TextMotion, TextPosition, TextStyle,
};

fn database() -> FontDatabase {
    let mut db = FontDatabase::new();
    db.load_font_bytes(include_bytes!("fonts/NotoSans.ttf").to_vec())
        .unwrap();
    db.load_font_bytes(include_bytes!("fonts/NotoSansArabic.ttf").to_vec())
        .unwrap();
    db.load_font_bytes(include_bytes!("fonts/ZenMaruGothic.ttf").to_vec())
        .unwrap();
    db
}

fn family(db: &FontDatabase, needle: &str) -> FontFamily {
    let name = db
        .family_names()
        .into_iter()
        .find(|name| {
            name.to_ascii_lowercase()
                .contains(&needle.to_ascii_lowercase())
        })
        .unwrap_or_else(|| panic!("no family containing {needle}"));
    FontFamily::named(name)
}

fn latin_style(db: &FontDatabase) -> TextStyle {
    TextStyle::new(20.0, vec![family(db, "Noto Sans")])
}

fn arabic_style(db: &FontDatabase) -> TextStyle {
    TextStyle::new(20.0, vec![family(db, "Noto Sans Arabic")])
}

fn mixed_style(db: &FontDatabase) -> TextStyle {
    TextStyle::new(
        20.0,
        vec![family(db, "Noto Sans"), family(db, "Noto Sans Arabic")],
    )
}

fn cjk_style(db: &FontDatabase) -> TextStyle {
    TextStyle::new(20.0, vec![family(db, "Zen Maru")])
}

fn layout(text: &str, style: &TextStyle, width: Option<f32>) -> TextLayout {
    TextEngine::new(database())
        .measure(text, style, width)
        .unwrap()
}

fn pos(byte: usize, affinity: CaretAffinity) -> TextPosition {
    TextPosition::new(byte, affinity)
}

fn row_center(layout: &TextLayout, row: usize) -> Point {
    let line = &layout.lines[row];
    Point::new(
        line.x_origin + line.width / 2.0,
        line.top + line.height / 2.0,
    )
}

fn boundaries(text: &str) -> Vec<usize> {
    let mut result: Vec<usize> = text
        .grapheme_indices(true)
        .map(|(index, _)| index)
        .collect();
    result.push(text.len());
    result.sort_unstable();
    result.dedup();
    result
}

#[test]
fn utf8_byte_offsets_never_map_into_characters() {
    let text = "aé日b"; // é is 2 bytes, 日 is 3 bytes
    let layout = layout(text, &latin_style(&database()), None);
    assert_eq!(layout.text, text);
    let valid = boundaries(text);
    assert_eq!(valid, vec![0, 1, 3, 6, 7]);
    for byte in [2, 4, 5, 8] {
        assert!(
            layout.caret(pos(byte, CaretAffinity::Downstream)).is_none(),
            "byte {byte} is inside a character and must not render a caret"
        );
        // Snapping lands on the start of the grapheme containing the byte.
        let snapped = valid
            .iter()
            .filter(|b| **b <= byte)
            .copied()
            .max()
            .unwrap_or(0);
        assert_eq!(layout.snap_to_grapheme(byte), snapped);
    }
    let mut xs = Vec::new();
    for byte in &valid {
        let caret = layout.caret(pos(*byte, CaretAffinity::Downstream)).unwrap();
        xs.push(caret.x);
    }
    for pair in xs.windows(2) {
        assert!(pair[1] > pair[0], "caret x must increase along LTR text");
    }
}

#[test]
fn combining_marks_form_single_positions() {
    let text = "e\u{301}f"; // e + combining acute, then f
    let layout = layout(text, &latin_style(&database()), None);
    assert_eq!(boundaries(text), vec![0, 3, 4]);
    // The combining sequence is one grapheme: no interior caret.
    assert!(layout.caret(pos(1, CaretAffinity::Downstream)).is_none());
    assert!(layout.caret(pos(2, CaretAffinity::Upstream)).is_none());
    assert_eq!(layout.snap_to_grapheme(2), 0);
    // Selecting exactly the accented grapheme yields one row rect.
    let rects = layout.selection_rects(Selection::new(
        pos(0, CaretAffinity::Downstream),
        pos(3, CaretAffinity::Upstream),
    ));
    assert_eq!(rects.len(), 1);
    // Hit testing inside the cluster snaps to one of its boundaries.
    let caret = layout.caret(pos(0, CaretAffinity::Downstream)).unwrap();
    let hit = layout.hit_test(Point::new(caret.x + 1.0, caret.top + caret.height / 2.0));
    assert!(
        hit.byte() == 0 || hit.byte() == 3,
        "hit inside the cluster, got {hit:?}"
    );
}

#[test]
fn ligature_clusters_expose_interior_grapheme_positions() {
    let text = "fi";
    let layout = layout(text, &latin_style(&database()), None);
    let ligature = layout
        .glyphs
        .iter()
        .find(|glyph| glyph.cluster_end - glyph.cluster_start > 1)
        .expect("Noto Sans shapes 'fi' into a multi-byte ligature cluster");
    assert_eq!((ligature.cluster_start, ligature.cluster_end), (0, 2));
    // Byte 1 (between f and i) is a grapheme boundary inside one glyph.
    let caret = layout.caret(pos(1, CaretAffinity::Downstream)).unwrap();
    let left = ligature.x;
    let right = ligature.x + ligature.width;
    assert!(
        caret.x > left && caret.x < right,
        "ligature caret {caret:?} must subdivide the glyph"
    );
    let hit = layout.hit_test(Point::new(caret.x, caret.top + caret.height / 2.0));
    assert_eq!(
        hit.byte(),
        1,
        "hit testing must round-trip the ligature boundary"
    );
    // Navigation steps through the ligature interior.
    let next = layout
        .apply_motion(TextMotion::GraphemeNext, pos(0, CaretAffinity::Downstream))
        .unwrap();
    assert_eq!(next.byte(), 1);
    let end = layout.apply_motion(TextMotion::GraphemeNext, next).unwrap();
    assert_eq!(end.byte(), 2);
}

#[test]
fn rtl_hit_testing_maps_edges_to_logical_start_and_end() {
    let text = "مرحبا";
    let layout = layout(text, &arabic_style(&database()), None);
    assert!(layout.lines[0].rtl);
    let line = &layout.lines[0];
    let y = line.top + line.height / 2.0;
    // Far right of an RTL row: logical start. Far left: logical end.
    let start = layout.hit_test(Point::new(line.x_origin + line.width + 50.0, y));
    assert_eq!(
        (start.byte(), start.affinity()),
        (0, CaretAffinity::Downstream)
    );
    let end = layout.hit_test(Point::new(line.x_origin - 50.0, y));
    assert_eq!(
        (end.byte(), end.affinity()),
        (text.len(), CaretAffinity::Upstream)
    );
    // The logical start caret renders to the right of the logical end
    // caret, with the full row width between them.
    let start_caret = layout.caret(pos(0, CaretAffinity::Downstream)).unwrap();
    let end_caret = layout
        .caret(pos(text.len(), CaretAffinity::Upstream))
        .unwrap();
    assert!(start_caret.x > end_caret.x + line.width / 2.0);
    // Visual motion walks the rendered columns right-to-left, one
    // grapheme at a time, ending at the logical end.
    let mut position = start;
    let mut bytes = vec![position.byte()];
    let mut previous_x = layout.caret(position).unwrap().x;
    while let Some(next) = layout.apply_motion(TextMotion::VisualLeft, position) {
        let caret = layout.caret(next).unwrap();
        assert!(
            caret.x < previous_x - 0.01,
            "visual left must move left: {previous_x} -> {}",
            caret.x
        );
        assert!(next.byte() > position.byte(), "logical order increases");
        previous_x = caret.x;
        position = next;
        bytes.push(position.byte());
    }
    assert_eq!(
        position,
        pos(text.len(), CaretAffinity::Upstream),
        "walk ends at the logical end, visited {bytes:?}"
    );
}

#[test]
fn caret_affinity_splits_bidi_run_boundaries() {
    let text = "abc مرحبا xyz";
    let layout = layout(text, &mixed_style(&database()), None);
    assert_eq!(layout.line_count(), 1);
    // Byte 4 is the boundary between the LTR space and the RTL word: its
    // two affinities render on opposite sides of the Arabic run.
    let downstream = layout.caret(pos(4, CaretAffinity::Downstream)).unwrap();
    let upstream = layout.caret(pos(4, CaretAffinity::Upstream)).unwrap();
    assert!(
        (downstream.x - upstream.x).abs() > 20.0,
        "run boundary affinities must render on opposite sides of the \
         Arabic run: {downstream:?} vs {upstream:?}"
    );
    // Downstream of the boundary sits at the right edge of the RTL word
    // (the leading edge of its first logical glyph); upstream at the end
    // of the preceding space.
    assert!(downstream.x > upstream.x);
    // Visual right from the downstream state leaves the Arabic word
    // entirely (visual motion, not logical).
    let moved = layout
        .apply_motion(TextMotion::VisualRight, pos(4, CaretAffinity::Downstream))
        .unwrap();
    assert!(
        moved.byte() >= 14,
        "expected to exit the Arabic run, got {moved:?}"
    );
    let moved_caret = layout.caret(moved).unwrap();
    assert!(moved_caret.x > downstream.x);
    // Visual left walks into the word, one grapheme at a time.
    let left1 = layout
        .apply_motion(TextMotion::VisualLeft, pos(4, CaretAffinity::Downstream))
        .unwrap();
    assert_eq!(left1.byte(), 6);
    let left2 = layout.apply_motion(TextMotion::VisualLeft, left1).unwrap();
    assert_eq!(left2.byte(), 8);
}

#[test]
fn mixed_direction_selection_yields_multiple_visual_rects() {
    let text = "abc مرحبا xyz";
    let layout = layout(text, &mixed_style(&database()), None);
    // Selecting "abc ␣م" covers visually disjoint spans: the Latin prefix
    // and the right edge of the Arabic word.
    let rects = layout.selection_rects(Selection::new(
        pos(0, CaretAffinity::Downstream),
        pos(6, CaretAffinity::Upstream),
    ));
    assert!(rects.len() >= 2, "bidi selection must split: {rects:?}");
    let mut sorted = rects.clone();
    sorted.sort_by(|a, b| a.origin.x.partial_cmp(&b.origin.x).unwrap());
    assert!(sorted[0].origin.x < sorted[1].origin.x);
    for rect in &rects {
        assert_eq!(rect.size.height, layout.lines[0].height);
    }
}

#[test]
fn cjk_positions_are_per_character() {
    let text = "こんにちは";
    let layout = layout(text, &cjk_style(&database()), None);
    assert_eq!(layout.line_count(), 1);
    for byte in [3, 6, 9, 12] {
        let caret = layout.caret(pos(byte, CaretAffinity::Downstream)).unwrap();
        let hit = layout.hit_test(Point::new(caret.x, caret.top + caret.height / 2.0));
        assert_eq!(hit.byte(), byte, "CJK round trip at byte {byte}");
    }
    let rects = layout.selection_rects(Selection::new(
        pos(0, CaretAffinity::Downstream),
        pos(9, CaretAffinity::Upstream),
    ));
    assert_eq!(rects.len(), 1, "single-row LTR selection is one rectangle");
}

#[test]
fn multiline_selection_covers_rows_and_endings() {
    let text = "aa\nbb\ncc";
    let layout = layout(text, &latin_style(&database()), None);
    assert_eq!(layout.line_count(), 3);
    // Absolute cluster mapping: row 1 glyphs start at byte 3, not 0.
    let row1_start = layout
        .glyphs
        .iter()
        .find(|glyph| glyph.row == 1)
        .map(|glyph| glyph.cluster_start)
        .unwrap();
    assert_eq!(row1_start, 3);
    // From mid "aa" to mid "bb": two rows, the first extended over its
    // selected line ending.
    let rects = layout.selection_rects(Selection::new(
        pos(1, CaretAffinity::Downstream),
        pos(4, CaretAffinity::Upstream),
    ));
    assert_eq!(rects.len(), 2, "{rects:?}");
    assert_eq!(rects[0].origin.y, layout.lines[0].top);
    assert_eq!(rects[1].origin.y, layout.lines[1].top);
    // The first row's rect reaches the row's full width (selected newline).
    assert!(rects[0].right() >= layout.lines[0].x_origin + layout.lines[0].width - 0.01);
    // Full selection: three rects.
    let all = layout.selection_rects(Selection::new(
        pos(0, CaretAffinity::Downstream),
        pos(8, CaretAffinity::Upstream),
    ));
    assert_eq!(all.len(), 3);
}

#[test]
fn empty_line_selection_produces_full_width_bar() {
    let text = "a\n\nb";
    let layout = layout(text, &latin_style(&database()), None);
    assert_eq!(layout.line_count(), 3);
    assert!(layout.lines[1].text.is_empty());
    let rects = layout.selection_rects(Selection::new(
        pos(0, CaretAffinity::Downstream),
        pos(4, CaretAffinity::Upstream),
    ));
    assert_eq!(rects.len(), 3, "{rects:?}");
    // The middle bar spans the line box width.
    let bar = &rects[1];
    assert_eq!(bar.origin.y, layout.lines[1].top);
    assert!(bar.size.width >= layout.size.width - 0.01);
    // Selecting up to (not across) the empty paragraph excludes it.
    let before = layout.selection_rects(Selection::new(
        pos(0, CaretAffinity::Downstream),
        pos(2, CaretAffinity::Upstream),
    ));
    assert_eq!(before.len(), 1);
}

#[test]
fn wrapped_lines_split_caret_affinity_across_rows() {
    let text = "The quick brown fox jumps over the lazy dog";
    let layout = layout(text, &latin_style(&database()), Some(180.0));
    assert!(layout.line_count() > 1);
    let row0 = &layout.lines[0];
    let row1 = &layout.lines[1];
    let boundary = layout
        .glyphs
        .iter()
        .filter(|glyph| glyph.row == 0)
        .map(|glyph| glyph.cluster_end)
        .max()
        .unwrap();
    // The same byte renders on row 0 (upstream) or row 1 (downstream).
    let up = layout
        .caret(pos(boundary, CaretAffinity::Upstream))
        .unwrap();
    let down = layout
        .caret(pos(boundary, CaretAffinity::Downstream))
        .unwrap();
    assert_eq!(up.row, 0);
    assert_eq!(down.row, 1);
    assert!((up.x - (row0.x_origin + row0.width)).abs() < 1.0);
    assert!((down.x - row1.x_origin).abs() < 1.0);
    // Hit testing at the row edges reproduces both states.
    let y0 = row0.top + row0.height / 2.0;
    let hit_end = layout.hit_test(Point::new(row0.x_origin + row0.width + 5.0, y0));
    assert_eq!(hit_end.byte(), boundary);
    let y1 = row1.top + row1.height / 2.0;
    let hit_start = layout.hit_test(Point::new(row1.x_origin - 5.0, y1));
    assert!(hit_start.byte() >= boundary);
    // Home/End are visual and row-local: End on row 0 (upstream state) is
    // the wrap boundary; Start on row 1 (downstream state) is the byte
    // after it.
    let row_end = layout
        .apply_motion(TextMotion::RowEnd, pos(boundary, CaretAffinity::Upstream))
        .unwrap();
    assert_eq!(row_end.byte(), boundary);
    let row_start = layout
        .apply_motion(
            TextMotion::RowStart,
            pos(boundary, CaretAffinity::Downstream),
        )
        .unwrap();
    assert!(
        row_start.byte() > boundary,
        "row start of row 1 is past the wrap, got {row_start:?}"
    );
}

#[test]
fn wrapped_selection_spans_rows() {
    let text = "The quick brown fox jumps over the lazy dog";
    let layout = layout(text, &latin_style(&database()), Some(180.0));
    let rows = layout.line_count();
    let rects = layout.selection_rects(Selection::new(
        pos(0, CaretAffinity::Downstream),
        pos(text.len(), CaretAffinity::Upstream),
    ));
    assert_eq!(rects.len(), rows, "one rect per wrapped row: {rects:?}");
    for (rect, line) in rects.iter().zip(&layout.lines) {
        assert_eq!(rect.origin.y, line.top);
        assert_eq!(rect.size.height, line.height);
    }
}

#[test]
fn empty_text_has_a_single_caret() {
    let layout = layout("", &latin_style(&database()), None);
    assert_eq!(layout.line_count(), 1);
    let hit = layout.hit_test(Point::new(100.0, 100.0));
    assert_eq!((hit.byte(), hit.affinity()), (0, CaretAffinity::Downstream));
    let caret = layout.caret(pos(0, CaretAffinity::Downstream)).unwrap();
    assert_eq!(caret.row, 0);
    assert!((caret.x - layout.lines[0].x_origin).abs() < 0.01);
    // Upstream at byte 0 normalizes to downstream.
    let normalized = layout.caret(pos(0, CaretAffinity::Upstream)).unwrap();
    assert_eq!(normalized, caret);
    assert!(
        layout
            .selection_rects(Selection::collapsed(pos(0, CaretAffinity::Downstream)))
            .is_empty()
    );
}

#[test]
fn empty_rows_anchor_at_their_paragraph_start() {
    // Under Unicode's default paragraph direction an empty paragraph is
    // LTR, so its caret anchors at x = 0 even between RTL paragraphs.
    // Explicit base direction is not supported yet (ADR-0027 limitation).
    let layout = layout("\nمرحبا", &arabic_style(&database()), Some(200.0));
    assert_eq!(layout.line_count(), 2);
    assert!(!layout.lines[0].rtl);
    let caret = layout.caret(pos(0, CaretAffinity::Downstream)).unwrap();
    assert_eq!(caret.row, 0);
    assert!((caret.x - 0.0).abs() < 0.01);
    // Upstream affinity cannot render at byte 0 (nothing precedes it) and
    // normalizes to the downstream caret.
    let normalized = layout.caret(pos(0, CaretAffinity::Upstream)).unwrap();
    assert_eq!(normalized, caret);
}

#[test]
fn positions_outside_bounds_clamp_deterministically() {
    let text = "a\nbc";
    let layout = layout(text, &latin_style(&database()), Some(50.0));
    let first = layout.hit_test(Point::new(-1000.0, -1000.0));
    assert_eq!(
        (first.byte(), first.affinity()),
        (0, CaretAffinity::Downstream)
    );
    let last = layout.hit_test(Point::new(1000.0, 1000.0));
    assert_eq!(last.byte(), text.len());
    // NaN behaves like negative infinity.
    let nan = layout.hit_test(Point::new(f32::NAN, f32::NAN));
    assert_eq!(nan, first);
    for _ in 0..100 {
        assert_eq!(layout.hit_test(Point::new(-1000.0, -1000.0)), first);
        assert_eq!(layout.hit_test(Point::new(1000.0, 1000.0)), last);
    }
}

#[test]
fn hit_testing_and_caret_round_trip_ltr() {
    let text = "Hello ZPUI, wrap me";
    let layout = layout(text, &latin_style(&database()), Some(120.0));
    for byte in boundaries(text) {
        let Some(caret) = layout.caret(pos(byte, CaretAffinity::Downstream)) else {
            continue;
        };
        let hit = layout.hit_test(Point::new(caret.x, caret.top + caret.height / 2.0));
        // Rendered boundaries round-trip exactly. Whitespace consumed by a
        // soft wrap has no visual column of its own; its downstream caret
        // shares the next rendered boundary's column (byte 11 here). A
        // downstream caret is only pinned to a column when a glyph starts
        // at the byte.
        let rendered = layout
            .glyphs
            .iter()
            .any(|glyph| glyph.cluster_start == byte);
        if rendered {
            assert_eq!(hit.byte(), byte, "round trip failed for byte {byte}");
        }
        // The hit position renders in the same visual column; kerned glyph
        // pairs may overlap by a small amount at the shared edge.
        let again = layout.caret(hit).unwrap();
        assert!(
            (again.x - caret.x).abs() < 2.0,
            "x must be stable for byte {byte}: {caret:?} -> {hit:?} -> {again:?}"
        );
    }
}

#[test]
fn hit_testing_and_caret_round_trip_rtl() {
    let text = "مرحبا بالعالم";
    let layout = layout(text, &arabic_style(&database()), None);
    for byte in boundaries(text) {
        for affinity in [CaretAffinity::Downstream, CaretAffinity::Upstream] {
            let Some(caret) = layout.caret(pos(byte, affinity)) else {
                continue;
            };
            let hit = layout.hit_test(Point::new(caret.x, caret.top + caret.height / 2.0));
            let again = layout.caret(hit).unwrap();
            assert!(
                hit.byte() == byte || (again.x - caret.x).abs() < 2.0,
                "round trip at byte {byte} ({affinity:?}): {caret:?} -> {hit:?} -> {again:?}; \
                 adjacent glyphs may share an edge within 2px, but the column must stay"
            );
        }
    }
}

#[test]
fn document_start_and_end_match_visual_extremes() {
    // Trailing newline: document end renders on the empty last row.
    let trailing = layout("a\n", &latin_style(&database()), None);
    assert_eq!(trailing.line_count(), 2);
    let end = trailing
        .apply_motion(TextMotion::DocumentEnd, pos(0, CaretAffinity::Downstream))
        .unwrap();
    assert_eq!((end.byte(), end.affinity()), (2, CaretAffinity::Downstream));
    assert_eq!(trailing.caret(end).unwrap().row, 1);
    let below = trailing.hit_test(Point::new(50.0, 100.0));
    assert_eq!(below, end);
    // Without a trailing newline the document end is the last glyph's edge.
    let plain = layout("ab", &latin_style(&database()), None);
    let end = plain
        .apply_motion(TextMotion::DocumentEnd, pos(0, CaretAffinity::Downstream))
        .unwrap();
    assert_eq!((end.byte(), end.affinity()), (2, CaretAffinity::Upstream));
    assert_eq!(plain.caret(end).unwrap().row, 0);
    let start = plain.apply_motion(TextMotion::DocumentStart, end).unwrap();
    assert_eq!(
        (start.byte(), start.affinity()),
        (0, CaretAffinity::Downstream)
    );
}

#[test]
fn key_motions_map_and_navigate() {
    assert_eq!(
        TextMotion::from_key(Key::Named(NamedKey::ArrowLeft), Modifiers::NONE),
        Some(TextMotion::VisualLeft)
    );
    assert_eq!(
        TextMotion::from_key(Key::Named(NamedKey::ArrowRight), Modifiers::NONE.control()),
        Some(TextMotion::WordNext)
    );
    assert_eq!(
        TextMotion::from_key(Key::Named(NamedKey::Home), Modifiers::NONE),
        Some(TextMotion::RowStart)
    );
    assert_eq!(
        TextMotion::from_key(Key::Named(NamedKey::End), Modifiers::NONE),
        Some(TextMotion::RowEnd)
    );
    assert_eq!(
        TextMotion::from_key(Key::Named(NamedKey::PageUp), Modifiers::NONE),
        None
    );
    assert_eq!(
        TextMotion::from_key(Key::Character('x'), Modifiers::NONE),
        None
    );

    let text = "hello world";
    let layout = layout(text, &latin_style(&database()), None);
    let mut position = pos(0, CaretAffinity::Downstream);
    position = layout
        .apply_motion(TextMotion::GraphemeNext, position)
        .unwrap();
    assert_eq!(position.byte(), 1);
    position = layout.apply_motion(TextMotion::WordNext, position).unwrap();
    assert_eq!(position.byte(), 5);
    position = layout.apply_motion(TextMotion::WordNext, position).unwrap();
    assert_eq!(position.byte(), 11);
    assert!(
        layout
            .apply_motion(TextMotion::WordNext, position)
            .is_none()
    );
    position = layout
        .apply_motion(TextMotion::WordPrevious, position)
        .unwrap();
    assert_eq!(position.byte(), 6);
    position = layout
        .apply_motion(TextMotion::WordPrevious, position)
        .unwrap();
    assert_eq!(position.byte(), 0);
    assert!(
        layout
            .apply_motion(TextMotion::VisualLeft, position)
            .is_none()
    );
    assert!(
        layout
            .apply_motion(TextMotion::GraphemePrevious, position)
            .is_none()
    );

    // Positions inside a grapheme cluster are rejected by navigation.
    let combining = TextEngine::new(database())
        .measure("e\u{301}x", &latin_style(&database()), None)
        .unwrap();
    assert!(
        combining
            .apply_motion(TextMotion::GraphemeNext, pos(1, CaretAffinity::Downstream))
            .is_none()
    );
}

#[test]
fn vertical_motion_preserves_the_visual_column() {
    let text = "aaaa\nbb";
    let layout = layout(text, &latin_style(&database()), None);
    // Caret at the end of the second row, then move up: nearest column on
    // row 0.
    let down = pos(6, CaretAffinity::Upstream);
    let up = layout.apply_motion(TextMotion::VisualUp, down).unwrap();
    let up_caret = layout.caret(up).unwrap();
    assert_eq!(up_caret.row, 0);
    assert!(up_caret.x > layout.lines[0].x_origin);
    let back = layout.apply_motion(TextMotion::VisualDown, up).unwrap();
    let back_caret = layout.caret(back).unwrap();
    assert_eq!(back_caret.row, 1);
    assert!(
        (back_caret.x - up_caret.x).abs() < 2.0,
        "vertical motion preserves the column"
    );
    // Up from the first row cannot move; down from the last row cannot.
    assert!(
        layout
            .apply_motion(TextMotion::VisualUp, pos(1, CaretAffinity::Downstream))
            .is_none()
    );
    assert!(layout.apply_motion(TextMotion::VisualDown, down).is_none());
}

#[test]
fn pointer_events_map_to_layout_positions() {
    let text = "pointer target";
    let layout = layout(text, &latin_style(&database()), None);
    let origin = Point::new(10.0, 20.0);
    let line = &layout.lines[0];
    let center = row_center(&layout, 0);
    let global = Point::new(origin.x + center.x, origin.y + center.y);
    let down = Event::pointer_down(global, PointerButton::Primary);
    let position = layout.position_for_pointer(&down, origin).unwrap();
    assert_eq!(position, layout.hit_test(center));
    assert!(line.width > 0.0);
    assert!(
        layout
            .position_for_pointer(&Event::key_down(Key::Character('a')), origin)
            .is_none()
    );
    // Drag support: extend a collapsed selection to the pointer position.
    let selection = Selection::collapsed(pos(0, CaretAffinity::Downstream)).extend_to(position);
    assert_eq!(selection.anchor().byte(), 0);
    assert!(!selection.is_collapsed());
}

#[test]
fn selection_model_normalizes_ranges() {
    let anchor = pos(8, CaretAffinity::Downstream);
    let focus = pos(2, CaretAffinity::Upstream);
    let backward = Selection::new(anchor, focus);
    assert_eq!(backward.direction(), SelectionDirection::Backward);
    assert_eq!(backward.range(), 2..8);
    assert_eq!(backward.focus(), focus);
    assert_eq!(backward.extend_to(anchor), Selection::new(anchor, anchor));
    assert!(backward.extend_to(anchor).is_collapsed());
}

#[test]
fn repeated_interaction_is_deterministic() {
    let text = "Wrap مرحبا and こんにちは together";
    let layout = layout(text, &mixed_style(&database()), Some(220.0));
    let line = &layout.lines[0];
    let points = [
        Point::new(-5.0, -5.0),
        Point::new(line.x_origin + 1.0, line.top + 1.0),
        Point::new(
            line.x_origin + line.width / 3.0,
            line.top + line.height / 2.0,
        ),
        Point::new(
            line.x_origin + line.width * 2.0 / 3.0,
            line.top + line.height / 2.0,
        ),
        Point::new(10_000.0, 10_000.0),
    ];
    let expected: Vec<_> = points.iter().map(|point| layout.hit_test(*point)).collect();
    for _ in 0..100 {
        for (point, value) in points.iter().zip(&expected) {
            assert_eq!(&layout.hit_test(*point), value);
        }
    }
    let selection = Selection::new(
        pos(0, CaretAffinity::Downstream),
        pos(text.len(), CaretAffinity::Upstream),
    );
    let rects = layout.selection_rects(selection);
    for _ in 0..100 {
        assert_eq!(layout.selection_rects(selection), rects);
    }
    assert!(!rects.is_empty());
    for rect in &rects {
        assert!(rect.size.width >= 0.0 && rect.size.height > 0.0);
    }
}

#[test]
fn paragraph_ranges_are_exposed() {
    let layout = layout("a\r\nbc", &latin_style(&database()), None);
    let paragraphs = layout.paragraphs();
    assert_eq!(paragraphs.len(), 2);
    assert_eq!(paragraphs[0].content, 0..1);
    assert_eq!(paragraphs[0].ending, 1..3);
    assert_eq!(paragraphs[1].content, 3..5);
    assert!(!paragraphs[1].has_ending());
}
