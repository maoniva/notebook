use drawing::{Colour, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::HitKind;
use interface_kit::{
    ControlId, ControlState, ControlStates, DrawContext, DrawnHeaderButton, GroupNumbers,
    HeaderButtonLook, Length, ListRows, Picture, PictureStep, PlaceInSet, Placing, Role, Style,
    Theme, View, column, opens_menu, views_by_key, with_kit_fonts,
};
use notebook_model::NoteId;
use reactive_values::{Reactive, Readable, derived};
use text_layout::{Paragraph, ParagraphStyle, TextColours};

use crate::headers::{HeaderLine, HeaderNote, InfoSidebarLook, ShownHeader, shown_headers};
use crate::note_actions::NoteActionsShows;
use crate::note_actions_views::{NoteActionsEvents, with_note_actions};
use crate::theme::{
    DATE_INK_PERCENT, DATE_STYLE, LABEL_GAP, LABEL_INK_PERCENT, LABEL_STYLE, LABEL_WIDTH,
    STRIP_HAIRLINE_WIDTH,
};

const THREE_DOTS: Picture = Picture {
    steps: &[
        PictureStep::Dot(5.5, 12.0, 1.6),
        PictureStep::Dot(12.0, 12.0, 1.6),
        PictureStep::Dot(18.5, 12.0, 1.6),
    ],
};

const HEADER_LABEL: &str = "Note Dates";
const NOTE_ACTIONS: &str = "Note Actions";

const WHOLE_AREA: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

/// What the info sidebar's views are given: how it shows, the notes it may give a header, the control it is described
/// inside, and the actions its presses and keys send.
#[derive(Debug)]
pub struct InfoSidebarProps<A> {
    /// How it shows.
    pub look: Reactive<InfoSidebarLook>,
    /// The notes in notebook order whose headers may show, where their text lies on screen as the notebook view
    /// scrolls, with the one after the last in view when there is one.
    pub notes: Reactive<Vec<HeaderNote>>,
    /// The action of a press on a header's date line, which switches how every date reads.
    pub dates_pressed: fn() -> A,
    /// The action of a press on a header's Note Actions button, given the header's note.
    pub note_actions_pressed: fn(NoteId) -> A,
    /// The action of a key that opens a menu, sent to a header's Note Actions button while it has the keyboard's
    /// focus, given the header's note.
    pub note_actions_used_by_key: fn(NoteId) -> A,
    /// The control each header is described inside, such as the sidebar's own control.
    pub described_in: ControlId,
    /// The actions of what opens over a header's Note Actions button.
    pub note_actions: NoteActionsEvents<A>,
}

impl<A> Clone for InfoSidebarProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for InfoSidebarProps<A> {}

/// The info sidebar's headers as views over the whole of the pane or panel it lies in, in its own coordinates.
///
/// They fade with the chrome: a header beside each note whose text is in view, cut to the part of the sidebar that
/// shows below the pin top, over what backs it on a phone's strip.
///
/// Each header is described as a group of its note's place in the notebook, holding a button for each date line whose
/// value is the date in words, and its Note Actions menu button, expanded while its menu or calendar is open, which
/// opens its menu on a key that opens a menu. A header or a part of it the clip cuts away wholly is not described.
///
/// Where the headers lie is a derived value of the notes' places on screen, which follow the notebook view's
/// scrolling, so a scroll moves the headers and draws again only a header that comes into view or whose words change.
#[must_use]
pub fn info_sidebar<A: Clone + 'static>(props: InfoSidebarProps<A>) -> View<A> {
    let (look, notes) = (props.look, props.notes);
    let headers = derived("info sidebar headers", move || {
        look.with(|look| notes.with(|notes| headers_in_clip(notes, look)))
    });
    let strip_backing = derived("info sidebar strip backing", move || {
        look.with(|look| {
            look.strip_paper.map(|paper| StripBacking {
                paper,
                hairline: look.theme.pane_border,
            })
        })
    });
    column((
        column(())
            .named("info sidebar strip backing")
            .style(WHOLE_AREA)
            .draw_from(strip_backing, |backing, context, display_list| {
                draw_strip_backing(backing.as_ref(), context, display_list);
            }),
        column((views_by_key(
            "note header",
            headers,
            ListRows {
                key_of: ShownHeader::key,
                props,
                set_up: note_header,
                on_press: None,
                on_menu: None,
            },
        )
        .style(WHOLE_AREA),))
        .named("info sidebar shown part")
        .style_from(look, |look| placed_at(look.clip()))
        .clips(),
    ))
    .named("info sidebar views")
    .style(WHOLE_AREA)
    .describe_in(props.described_in)
    .group_numbers_from(look, |look| GroupNumbers {
        opacity: look.opacity,
        ..GroupNumbers::NONE
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct StripBacking {
    paper: Colour,
    hairline: Colour,
}

fn draw_strip_backing(
    backing: Option<&StripBacking>,
    context: &DrawContext,
    display_list: &mut DisplayList,
) {
    let Some(backing) = backing else {
        return;
    };
    let size = context.size();
    display_list.push(drawing::DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), size),
        colour: backing.paper,
    });
    display_list.push(drawing::DisplayItem::FillRect {
        rect: Rect::new(
            Point::new(0.0, 0.0),
            Size::new(STRIP_HAIRLINE_WIDTH, size.height),
        ),
        colour: backing.hairline,
    });
}

fn headers_in_clip(notes: &[HeaderNote], look: &InfoSidebarLook) -> Vec<ShownHeader> {
    let clip = look.clip().origin;
    shown_headers(notes, look)
        .into_iter()
        .map(|header| ShownHeader {
            place: Rect::new(
                Point::new(
                    header.place.origin.x - clip.x,
                    header.place.origin.y - clip.y,
                ),
                header.place.size,
            ),
            ..header
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
struct LineShown {
    line: HeaderLine,
    theme: Theme,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ButtonShown {
    size: Size,
    theme: Theme,
}

fn note_header<A: Clone + 'static>(
    _: u64,
    data: Reactive<ShownHeader>,
    props: InfoSidebarProps<A>,
) -> View<A> {
    let look = props.look;
    let note = data.with(|header| header.note);
    let line = |index: usize| {
        let shown = derived("note header line shown", move || LineShown {
            line: data.with(|header| header.lines[index].clone()),
            theme: look.with(|look| look.theme),
        });
        let place = derived("note header line place", move || {
            data.with(|header| within_header(header, header.line_rect(index)))
        });
        let label = derived("note header line label", move || {
            data.with(|header| header.lines[index].label.to_owned())
        });
        let date_words = derived("note header line date", move || {
            data.with(|header| header.lines[index].date.clone())
        });
        column(())
            .named(if index == 0 {
                "note header first line"
            } else {
                "note header second line"
            })
            .style_from(place, |rect| placed_at(*rect))
            .draw_from(shown, draw_line)
            .hit_kind(HitKind::Control)
            .on_press((props.dates_pressed)())
            .describe(Role::Button, label)
            .described_where_shown()
            .describe_value(date_words)
    };
    let place_in_set = derived("note header place in set", move || PlaceInSet {
        number: data.with(|header| header.number),
        count: look.with(|look| look.note_count),
    });
    column((line(0), line(1), note_actions_button(data, note, props)))
        .style_from(data, |header| placed_at(header.place))
        .describe(Role::Group, HEADER_LABEL)
        .described_where_shown()
        .describe_place_in_set_from(place_in_set, |place| Some(*place))
}

fn note_actions_button<A: Clone + 'static>(
    data: Reactive<ShownHeader>,
    note: NoteId,
    props: InfoSidebarProps<A>,
) -> View<A> {
    let look = props.look;
    let button_shown = derived("note actions shown", move || {
        look.with(|look| ButtonShown {
            size: look.note_actions_size(),
            theme: look.theme,
        })
    });
    let button_place = derived("note actions place", move || {
        let size = look.with(InfoSidebarLook::note_actions_size);
        data.with(|header| within_header(header, header.note_actions_rect(size)))
    });
    let expanded = derived("note actions expanded", move || {
        look.with(|look| {
            (look.note_actions.as_ref()).is_some_and(|open| {
                open.note == note && !matches!(open.shows, NoteActionsShows::Dialog(_))
            })
        })
    });
    with_note_actions(
        column(())
            .named("note actions button")
            .style_from(button_place, |rect| placed_at(*rect))
            .draw_from(button_shown, draw_note_actions)
            .hit_kind(HitKind::Control)
            .on_press((props.note_actions_pressed)(note))
            .on_keys(opens_menu, (props.note_actions_used_by_key)(note))
            .describe(Role::MenuButton, NOTE_ACTIONS)
            .described_where_shown()
            .describe_states_from(expanded, |expanded| {
                ControlStates::NONE.with_if(ControlState::Expanded, *expanded)
            }),
        look,
        note,
        props.note_actions,
    )
}

fn within_header(header: &ShownHeader, rect: Rect) -> Rect {
    let origin = header.place.origin;
    Rect::new(
        Point::new(rect.origin.x - origin.x, rect.origin.y - origin.y),
        rect.size,
    )
}

fn draw_line(shown: &LineShown, _: &DrawContext, display_list: &mut DisplayList) {
    let label_ink = share_of(shown.theme.ink, LABEL_INK_PERCENT);
    let date_ink = share_of(shown.theme.ink, DATE_INK_PERCENT);
    let words = [
        (shown.line.label.to_uppercase(), LABEL_STYLE, 0.0, label_ink),
        (
            shown.line.date.clone(),
            DATE_STYLE,
            LABEL_WIDTH + LABEL_GAP,
            date_ink,
        ),
    ];
    for (text, style, left, ink) in words {
        lay_out(&text, style).draw(
            Point::new(left, 0.0),
            TextColours {
                ink,
                highlight: ink,
            },
            display_list,
        );
    }
}

fn draw_note_actions(shown: &ButtonShown, context: &DrawContext, display_list: &mut DisplayList) {
    let look = if context.hovered() {
        HeaderButtonLook::Hovered
    } else {
        HeaderButtonLook::Plain
    };
    DrawnHeaderButton {
        place: Rect::new(Point::new(0.0, 0.0), shown.size),
        picture: THREE_DOTS,
        look,
    }
    .draw(&shown.theme, display_list);
}

fn lay_out(text: &str, style: ParagraphStyle) -> text_layout::ParagraphLayout {
    with_kit_fonts(|fonts| fonts.lay_out_paragraph(Paragraph::plain(text, style), u16::MAX))
}

fn share_of(ink: Colour, percent: u16) -> Colour {
    Colour {
        alpha: u8::try_from(u16::from(ink.alpha) * percent / 100).unwrap_or(u8::MAX),
        ..ink
    }
}

const fn placed_at(rect: Rect) -> Style {
    Style {
        width: Length::Fixed(rect.size.width),
        height: Length::Fixed(rect.size.height),
        placing: Placing::At(rect.origin),
        ..Style::COLUMN
    }
}
