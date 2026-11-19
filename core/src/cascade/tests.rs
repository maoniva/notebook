use super::*;

fn run(range: Range<usize>, family: &str) -> Named {
    Named {
        utf16: range,
        family: family.to_owned(),
        variations: Vec::new(),
        spacing: 0.0,
    }
}

#[test]
fn plain_latin_and_punctuation_skip_core_text() {
    assert!(!needs_cascade("Accents: café, naïve, Dvořák, Łódź — “quoted” → done"));
    assert!(needs_cascade("עברית"));
    assert!(needs_cascade("日本語"));
    assert!(needs_cascade("😀"));
}

#[test]
fn utf16_runs_become_byte_ranges() {
    let text = "ab שלום cd";
    let runs = byte_ranges(text, &[run(3..7, "SF Hebrew")]);
    assert_eq!(
        runs,
        vec![FamilyRun {
            bytes: 3..11,
            family: "SF Hebrew".to_owned(),
            variations: Vec::new(),
            spacing: 0.0,
        }]
    );
    assert_eq!(&text[runs[0].bytes.clone()], "שלום");
}

#[test]
fn surrogate_pairs_count_two_units() {
    let text = "a😀b日";
    let runs = byte_ranges(text, &[run(1..3, "Apple Color Emoji"), run(4..5, "Hiragino Sans")]);
    assert_eq!(runs[0].bytes, 1..5);
    assert_eq!(runs[1].bytes, 6..9);
}

#[test]
fn adjacent_runs_of_one_family_merge() {
    let text = "日本語です";
    let runs = byte_ranges(text, &[run(0..2, "Hiragino Sans"), run(2..3, "Hiragino Sans"), run(3..5, "PingFang")]);
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].bytes, 0..9);
    assert_eq!(runs[1].bytes, 9..15);
}

#[test]
fn empty_and_out_of_range_runs_are_dropped_or_clamped() {
    let runs = byte_ranges("abc", &[run(1..1, "X"), run(2..9, "Y")]);
    assert_eq!(
        runs,
        vec![FamilyRun {
            bytes: 2..3,
            family: "Y".to_owned(),
            variations: Vec::new(),
            spacing: 0.0,
        }]
    );
}

#[test]
fn garbage_is_not_a_drawable_font() {
    assert!(!drawable(b"not a font", 0));
    assert_eq!(postscript_name(b"not a font", 0), None);
}

#[test]
fn runs_with_other_variations_stay_apart() {
    let mut light = run(2..3, "PingFang");
    light.variations = vec![(*b"wght", 300.0)];
    let runs = byte_ranges("日本語", &[run(0..2, "PingFang"), light]);
    assert_eq!(runs.len(), 2);
}

#[test]
fn settings_render_axes_and_can_drop_the_weight() {
    let run = FamilyRun {
        bytes: 0..3,
        family: "CJK".to_owned(),
        variations: vec![(*b"wght", 542.0), (*b"opsz", 20.0)],
        spacing: 0.0,
    };
    assert_eq!(run.settings(true), "\"wght\" 542, \"opsz\" 20");
    assert_eq!(run.settings(false), "\"opsz\" 20");
}

fn sfnt(tags: &[&[u8; 4]]) -> Vec<u8> {
    let mut data = vec![0, 1, 0, 0, 0, tags.len() as u8, 0, 0, 0, 0, 0, 0];
    for tag in tags {
        data.extend_from_slice(*tag);
        data.extend_from_slice(&[0; 12]);
    }
    data
}

#[test]
fn hidden_outline_tables_are_renamed_in_every_face() {
    let face = sfnt(&[b"cmap", b"hvgl", b"maxp"]);
    let mut collection = b"ttcf".to_vec();
    collection.extend_from_slice(&[0, 1, 0, 0, 0, 0, 0, 2]);
    let first = 12 + 8;
    collection.extend_from_slice(&(first as u32).to_be_bytes());
    collection.extend_from_slice(&((first + face.len()) as u32).to_be_bytes());
    collection.extend_from_slice(&face);
    collection.extend_from_slice(&face);
    assert!(rename_hidden_outlines(&mut collection));
    let renamed = collection.windows(4).filter(|window| *window == b"hvgm").count();
    assert_eq!(renamed, 2);
    assert!(!collection.windows(4).any(|window| window == b"hvgl"));
}

#[test]
fn fonts_without_hidden_outlines_are_left_alone() {
    let mut face = sfnt(&[b"cmap", b"glyf"]);
    let before = face.clone();
    assert!(!rename_hidden_outlines(&mut face));
    assert_eq!(face, before);
}

#[test]
fn emoji_runs_take_core_texts_wider_advance_as_spacing() {
    let emoji = CoreTextRun {
        utf16: 0..4,
        postscript: ".AppleColorEmojiUI".to_owned(),
        path: None,
        width: 46.0,
        glyphs: 2,
        variations: Vec::new(),
    };
    assert_eq!(emoji.spacing(17.0, 0.0), 6.0);
    let devanagari = CoreTextRun {
        postscript: ".SFDevanagari-Regular".to_owned(),
        ..emoji.clone()
    };
    assert_eq!(devanagari.spacing(17.0, 0.34), 0.34);
    let hebrew = CoreTextRun {
        postscript: ".SFHebrew-Regular".to_owned(),
        variations: vec![(*b"opsz", 17.0)],
        ..emoji
    };
    assert_eq!(hebrew.spacing(17.0, -0.43), 0.0);
}

fn trak(sizes: &[(f32, i16)], track: i32) -> Vec<u8> {
    let data = 12usize;
    let size_table = data + 8 + 8;
    let values = size_table + 4 * sizes.len();
    let mut bytes = vec![0, 1, 0, 0, 0, 0, 0, data as u8, 0, 0, 0, 0];
    bytes.extend_from_slice(&1u16.to_be_bytes());
    bytes.extend_from_slice(&(sizes.len() as u16).to_be_bytes());
    bytes.extend_from_slice(&(size_table as u32).to_be_bytes());
    bytes.extend_from_slice(&track.to_be_bytes());
    bytes.extend_from_slice(&256u16.to_be_bytes());
    bytes.extend_from_slice(&(values as u16).to_be_bytes());
    for (size, _) in sizes {
        bytes.extend_from_slice(&((size * 65536.0) as i32).to_be_bytes());
    }
    for (_, value) in sizes {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    bytes
}

#[test]
fn the_normal_track_is_read_and_interpolated_by_size() {
    let table = trak(&[(12.0, 0), (17.0, 20), (28.0, 0)], 0);
    assert_eq!(track_from(&table, 1000, 17.0), Some(0.34));
    assert_eq!(track_from(&table, 1000, 6.0), Some(0.0));
    assert!((track_from(&table, 1000, 14.5).unwrap() - 10.0 / 1000.0 * 14.5).abs() < 1e-5);
}

#[test]
fn a_table_without_the_normal_track_gives_nothing() {
    let table = trak(&[(17.0, 20)], 65536);
    assert_eq!(track_from(&table, 1000, 17.0), None);
    assert_eq!(track_from(b"short", 1000, 17.0), None);
}

#[test]
fn mapped_fonts_rename_hidden_outlines_without_touching_the_file() {
    let mut font = vec![0u8; 12 + 16];
    font[0..4].copy_from_slice(&[0, 1, 0, 0]);
    font[4..6].copy_from_slice(&1u16.to_be_bytes());
    font[12..16].copy_from_slice(&HIDDEN_OUTLINES);
    let path = std::env::temp_dir().join(format!("nb-mapped-{}.ttf", std::process::id()));
    std::fs::write(&path, &font).unwrap();
    let blob = mapped(path.to_str().unwrap()).unwrap();
    assert_eq!(&blob.as_ref()[12..16], &RENAMED_OUTLINES);
    assert_eq!(&std::fs::read(&path).unwrap()[12..16], &HIDDEN_OUTLINES);
    std::fs::remove_file(path).unwrap();
}

#[cfg(target_vendor = "apple")]
#[test]
fn core_text_typesetter_registers_only_the_system_font_up_front() {
    use crate::layout::{Style, Typesetter};
    use crate::text::Paragraph;
    let mut typesetter = Typesetter::with_core_text_cascade(Style::notes(3.0, 375.0, 20.0));
    assert!(typesetter.system_family.is_some());
    assert_eq!(typesetter.fonts.collection.family_names().count(), 1);
    let layout = typesetter.layout(&Paragraph::plain("Hello 日本語 😀"));
    assert_eq!(layout.len(), 1);
    assert!(typesetter.fonts.collection.family_names().count() >= 3);
}
