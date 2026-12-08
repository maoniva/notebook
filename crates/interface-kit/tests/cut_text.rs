use drawing::{DisplayItem, DisplayList, GlyphRun};
use geometry::{Point, Size};
use host_contract::{App, HostEvent, HostEventKind};
use interface_kit::{
    KitParts, Length, Style, TextLook, Theme, View, column, cut_text, cut_to_width,
};
use reactive_values::{Reactive, set_time_limit_clock};
use text_layout::{Fonts, TextColours};

use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

#[derive(Debug)]
struct Model;

#[derive(Clone, Copy, Debug)]
struct Values {
    words: Reactive<String>,
}

const EIGHTY_WIDE: Style = Style {
    width: Length::Fixed(80.0),
    ..Style::COLUMN
};

fn words_in_a_narrow_column(values: &Values) -> View<()> {
    column((
        column((cut_text(TextLook::LABEL, values.words).named("words"),))
            .style(EIGHTY_WIDE)
            .named("narrow column"),
    ))
    .named("root")
}

const fn no_other_events(_: &Model, _: &HostEvent) -> Option<()> {
    None
}

fn glyph_runs(items: &DisplayList, runs: &mut Vec<GlyphRun>) {
    for item in items.items() {
        match item {
            DisplayItem::GlyphRun(run) => runs.push(run.clone()),
            DisplayItem::Group(group) => glyph_runs(&group.items, runs),
            DisplayItem::Clip { items, .. } => glyph_runs(items, runs),
            _ => {}
        }
    }
}

fn glyphs_of(items: &DisplayList) -> Vec<Vec<u32>> {
    let mut runs = Vec::new();
    glyph_runs(items, &mut runs);
    runs.into_iter()
        .map(|run| run.glyphs.iter().map(|glyph| glyph.id).collect())
        .collect()
}

fn cut_glyphs(text: &str, width: u16) -> Vec<Vec<u32>> {
    let mut fonts = Fonts::bundled();
    let laid_out = cut_to_width(&mut fonts, text, Theme::LIGHT.sizes.label, width);
    let mut items = DisplayList::new();
    laid_out.draw(
        Point::new(0.0, 0.0),
        TextColours {
            ink: Theme::LIGHT.ink,
            highlight: Theme::LIGHT.ink,
        },
        &mut items,
    );
    glyphs_of(&items)
}

#[test]
fn a_cut_text_shows_as_much_of_its_line_as_its_width_holds_ending_in_an_ellipsis() {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: Model,
        make_values: |_| Values {
            words: Reactive::new("words", "A line far too long for its column".to_owned()),
        },
        stamp_values: |_, _| {},
        root: words_in_a_narrow_column,
        apply: |model, ()| model,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(300.0, 100.0), 1.0)),
    ));

    let frame = app.draw_frame(frame_at(0));

    assert_eq!(
        glyphs_of(&frame.display_list),
        cut_glyphs("A line far too long for its column", 80)
    );
    assert_ne!(
        cut_glyphs("A line far too long for its column", 80),
        cut_glyphs("A line far too long for its column", 400)
    );
}
