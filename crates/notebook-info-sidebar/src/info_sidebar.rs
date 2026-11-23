use std::collections::HashMap;
use std::ops::Range;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::PointerEvent;
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, HeaderButton,
    HeaderButtonPlace, Picture, PictureStep, PlaceInSet, Role, Theme,
};
use notebook_editor::DatesRead;
use notebook_model::{NoteId, Time};
use text_layout::{
    Fonts, Paragraph, ParagraphLayout, ParagraphStyle, StyledRange, TextColours, TextStyle,
};

use crate::dates::{date_words, written_day_words};
use crate::header_places::{HEADER_HEIGHT, HeaderRoom, NoteTextOnScreen, place_headers};

const HEADER_LEFT_PADDING: f32 = 16.0;
const HEADER_RIGHT_PADDING: f32 = 8.0;
const LINE_HEIGHT: f32 = 16.0;
const LINE_GAP: f32 = 2.0;
const LABEL_WIDTH: f32 = 48.0;
const LABEL_GAP: f32 = 6.0;
const LABEL_INK_PERCENT: u16 = 26;
const DATE_INK_PERCENT: u16 = 50;
const LABEL_STYLE: ParagraphStyle = ParagraphStyle {
    font_size: 10,
    line_height: 16,
    weight: 500,
    bold_weight: 750,
};
const DATE_STYLE: ParagraphStyle = ParagraphStyle {
    font_size: 11,
    line_height: 16,
    weight: 400,
    bold_weight: 750,
};
const HEADER_CONTROL: &str = "note header";
const CREATED: &str = "Created";
const WRITTEN: &str = "Written";
const NOTE_ACTIONS: &str = "Note Actions";
const NOTE_ACTIONS_GAP_TO_EDGE: f32 = 8.0;
const PARTS_OF_A_HEADER: u64 = 4;
const THREE_DOTS: Picture = Picture {
    steps: &[
        PictureStep::Dot(5.5, 12.0, 1.6),
        PictureStep::Dot(12.0, 12.0, 1.6),
        PictureStep::Dot(18.5, 12.0, 1.6),
    ],
};
const EDITED: &str = "Edited";
const HEADER_LABEL: &str = "Note Dates";

/// A note the info sidebar may give a header: where its text lies on screen, which of the notebook's notes it is,
/// and its dates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderNote {
    /// Where its text lies on screen.
    pub text: NoteTextOnScreen,
    /// Its place in the notebook, from 1.
    pub number: usize,
    /// When a person began it.
    pub created: Time,
    /// When a person last changed it.
    pub modified: Time,
    /// The day a person says it was written, as days since the Unix epoch, when one is set.
    pub written: Option<i32>,
}

/// What the info sidebar is built from at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InfoSidebarScene<'a> {
    /// The notes in notebook order whose headers may show, with the one after the last in view when there is one.
    pub notes: &'a [HeaderNote],
    /// How many notes the notebook holds.
    pub note_count: usize,
    /// Where the sidebar's content is laid out, at its whole width.
    pub content: Rect,
    /// The part of the app area the sidebar covers now.
    pub shown: Rect,
    /// The highest a header of a note being read rises.
    pub pin_top: f32,
    /// The wall clock's time now, which relative dates count from.
    pub now: Time,
    /// How the dates read.
    pub dates_read: DatesRead,
    /// The theme its Note Actions buttons are drawn in.
    pub theme: Theme,
}

/// The info sidebar's headers, built for one moment: a header beside each note whose text is in view.
///
/// Each holds the note's Created line, or Written when a written day is set, its Edited line, and a Note Actions
/// button.
///
/// It keeps the words it laid out for the moment before, so that scrolling lays out only words it has not shown.
#[derive(Clone, Debug, Default)]
pub struct InfoSidebar {
    laid_out: HashMap<(String, bool), ParagraphLayout>,
    headers: Vec<BuiltHeader>,
    note_actions: HashMap<NoteId, HeaderButton>,
    content: Rect,
    clip: Rect,
    note_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct BuiltHeader {
    note: NoteId,
    number: usize,
    top: f32,
    lines: [BuiltLine; 2],
}

#[derive(Clone, Debug, PartialEq)]
struct BuiltLine {
    label: &'static str,
    date: String,
}

impl InfoSidebar {
    /// Builds the headers of `scene`, laying out with `fonts` the words not laid out for the moment before.
    pub fn build(&mut self, fonts: &mut Fonts, scene: InfoSidebarScene<'_>) {
        let texts: Vec<NoteTextOnScreen> = scene.notes.iter().map(|note| note.text).collect();
        let room = HeaderRoom {
            pin_top: scene.pin_top,
            bottom: scene.content.origin.y + scene.content.size.height,
        };
        let places = place_headers(&texts, room);
        self.headers = places
            .iter()
            .filter_map(|place| {
                let note = scene
                    .notes
                    .iter()
                    .find(|note| note.text.note == place.note)?;
                let first_line = note.written.map_or_else(
                    || BuiltLine {
                        label: CREATED,
                        date: date_words(note.created, scene.now, scene.dates_read),
                    },
                    |day| BuiltLine {
                        label: WRITTEN,
                        date: written_day_words(day, scene.now, false),
                    },
                );
                Some(BuiltHeader {
                    note: note.note_id(),
                    number: note.number,
                    top: place.top,
                    lines: [
                        first_line,
                        BuiltLine {
                            label: EDITED,
                            date: date_words(note.modified, scene.now, scene.dates_read),
                        },
                    ],
                })
            })
            .collect();
        self.content = scene.content;
        self.clip = clipped_below(scene.shown, scene.pin_top);
        self.note_count = scene.note_count;
        self.lay_out_words(fonts);
        self.place_note_actions(&scene.theme);
    }

    fn place_note_actions(&mut self, theme: &Theme) {
        let mut before = std::mem::take(&mut self.note_actions);
        let width = f32::from(theme.sizes.sidebar_button_width);
        let height = f32::from(theme.sizes.sidebar_button_height);
        let left =
            self.content.origin.x + self.content.size.width - NOTE_ACTIONS_GAP_TO_EDGE - width;
        for header in &self.headers {
            let mut button = before.remove(&header.note).unwrap_or_else(|| {
                HeaderButton::new(
                    ControlId::new(HEADER_CONTROL, note_actions_part(header.number)),
                    NOTE_ACTIONS,
                    THREE_DOTS,
                    *theme,
                )
            });
            button.set_theme(*theme);
            button.place(HeaderButtonPlace {
                top_left: Point::new(left, header.top + ((HEADER_HEIGHT - height) / 2.0).round()),
                shown: self.clip,
            });
            self.note_actions.insert(header.note, button);
        }
    }

    /// Follows the pointer over the headers' Note Actions buttons, and says which note's was pressed.
    pub fn handle_pointer(&mut self, pointer: &PointerEvent) -> NoteActionsPress {
        let mut press = NoteActionsPress::default();
        for (note, button) in &mut self.note_actions {
            let response = button.handle_pointer(pointer);
            press.taken |= response.taken;
            press.redraw |= response.redraw;
            if response.pressed {
                press.pressed = Some(*note);
            }
        }
        press
    }

    /// Where the Note Actions button of `note`'s header shows, while its header does.
    #[must_use]
    pub fn note_actions_button(&self, note: NoteId) -> Option<Rect> {
        self.note_actions.get(&note)?.shown_rect()
    }

    /// The note whose header's Note Actions button is described with `id`.
    #[must_use]
    pub fn note_of_actions_button(&self, id: ControlId) -> Option<NoteId> {
        self.headers
            .iter()
            .find(|header| ControlId::new(HEADER_CONTROL, note_actions_part(header.number)) == id)
            .map(|header| header.note)
    }

    /// The id the Note Actions button of `note`'s header is described with, while its header shows.
    #[must_use]
    pub fn note_actions_button_id(&self, note: NoteId) -> Option<ControlId> {
        let header = self.headers.iter().find(|header| header.note == note)?;
        Some(ControlId::new(
            HEADER_CONTROL,
            note_actions_part(header.number),
        ))
    }

    /// Draws the headers in `theme`'s ink, within the part of the sidebar that shows below the pin top.
    pub fn draw(&self, theme: &Theme, display_list: &mut DisplayList) {
        if self.headers.is_empty() || self.clip.size.width <= 0.0 {
            return;
        }
        let mut items = DisplayList::new();
        let label_ink = share_of(theme.ink, LABEL_INK_PERCENT);
        let date_ink = share_of(theme.ink, DATE_INK_PERCENT);
        for header in &self.headers {
            for (index, line) in header.lines.iter().enumerate() {
                let top = line_top(header.top, index);
                let left = self.content.origin.x + HEADER_LEFT_PADDING;
                let words = [
                    ((line.label.to_uppercase(), true), left, label_ink),
                    (
                        (line.date.clone(), false),
                        left + LABEL_WIDTH + LABEL_GAP,
                        date_ink,
                    ),
                ];
                for (key, words_left, ink) in words {
                    if let Some(layout) = self.laid_out.get(&key) {
                        layout.draw(
                            Point::new(words_left, top),
                            TextColours {
                                ink,
                                highlight: ink,
                            },
                            &mut items,
                        );
                    }
                }
            }
        }
        display_list.push(DisplayItem::Clip {
            rect: self.clip,
            corner_radius: 0.0,
            items,
        });
        for header in &self.headers {
            if let Some(button) = self.note_actions.get(&header.note) {
                button.draw(display_list);
            }
        }
    }

    /// Whether `point` is on a date line of a header, where a press switches how dates read.
    #[must_use]
    pub fn date_holds(&self, point: Point) -> bool {
        self.headers.iter().any(|header| {
            (0..header.lines.len()).any(|index| self.line_rect(header.top, index).contains(point))
        })
    }

    /// Describes each header as a group of its note's place in the notebook, inside `parent`, holding a button for
    /// each date line whose value is the date in words, and its Note Actions menu button, expanded while `expanded`'s
    /// actions are open.
    pub fn describe(
        &self,
        (parent, expanded): (ControlId, Option<NoteId>),
        descriptions: &mut ControlDescriptions,
    ) {
        for header in &self.headers {
            let number = u64::try_from(header.number).unwrap_or(u64::MAX);
            let id = ControlId::new(HEADER_CONTROL, number.saturating_mul(PARTS_OF_A_HEADER));
            descriptions.push(ControlDescription {
                id,
                parent: Some(parent),
                role: Role::Group,
                label: HEADER_LABEL.to_owned(),
                value: None,
                rect: self.clipped(Rect::new(
                    Point::new(self.content.origin.x, header.top),
                    Size::new(self.content.size.width, HEADER_HEIGHT),
                )),
                states: ControlStates::NONE,
                place_in_set: Some(PlaceInSet {
                    number: header.number,
                    count: self.note_count,
                }),
                problem: None,
            });
            for (index, line) in header.lines.iter().enumerate() {
                descriptions.push(ControlDescription {
                    id: ControlId::new(
                        HEADER_CONTROL,
                        number.saturating_mul(PARTS_OF_A_HEADER)
                            + u64::try_from(index).unwrap_or(0)
                            + 1,
                    ),
                    parent: Some(id),
                    role: Role::Button,
                    label: line.label.to_owned(),
                    value: Some(line.date.clone()),
                    rect: self.clipped(self.line_rect(header.top, index)),
                    states: ControlStates::NONE,
                    place_in_set: None,
                    problem: None,
                });
            }
            if let Some(mut button) = self
                .note_actions
                .get(&header.note)
                .and_then(|button| button.describe(Some(id)))
            {
                button.role = Role::MenuButton;
                button.states = button
                    .states
                    .with_if(ControlState::Expanded, expanded == Some(header.note));
                descriptions.push(button);
            }
        }
    }

    fn lay_out_words(&mut self, fonts: &mut Fonts) {
        let mut before = std::mem::take(&mut self.laid_out);
        for header in &self.headers {
            for line in &header.lines {
                for key in [
                    (line.label.to_uppercase(), true),
                    (line.date.clone(), false),
                ] {
                    let layout = before
                        .remove(&key)
                        .unwrap_or_else(|| lay_out(fonts, &key.0, style_of(key.1)));
                    self.laid_out.insert(key, layout);
                }
            }
        }
    }

    fn line_rect(&self, header_top: f32, index: usize) -> Rect {
        let left = self.content.origin.x + HEADER_LEFT_PADDING;
        let right = self.content.origin.x + self.content.size.width - HEADER_RIGHT_PADDING;
        let rect = Rect::new(
            Point::new(left, line_top(header_top, index)),
            Size::new((right - left).max(0.0), LINE_HEIGHT),
        );
        self.clipped(rect)
    }

    fn clipped(&self, rect: Rect) -> Rect {
        rect.overlap(self.clip)
            .unwrap_or_else(|| Rect::new(rect.origin, Size::new(0.0, 0.0)))
    }
}

fn line_top(header_top: f32, index: usize) -> f32 {
    let lines_height = LINE_HEIGHT.mul_add(2.0, LINE_GAP);
    let first = header_top + ((HEADER_HEIGHT - lines_height) / 2.0).round();
    if index == 0 {
        first
    } else {
        first + LINE_HEIGHT + LINE_GAP
    }
}

fn clipped_below(shown: Rect, pin_top: f32) -> Rect {
    let top = shown.origin.y.max(pin_top);
    let bottom = shown.origin.y + shown.size.height;
    Rect::new(
        Point::new(shown.origin.x, top),
        Size::new(shown.size.width, (bottom - top).max(0.0)),
    )
}

const fn style_of(label: bool) -> ParagraphStyle {
    if label { LABEL_STYLE } else { DATE_STYLE }
}

fn share_of(ink: Colour, percent: u16) -> Colour {
    Colour {
        alpha: u8::try_from(u16::from(ink.alpha) * percent / 100).unwrap_or(u8::MAX),
        ..ink
    }
}

fn lay_out(fonts: &mut Fonts, text: &str, style: ParagraphStyle) -> ParagraphLayout {
    let styled_ranges = [StyledRange {
        range: Range {
            start: 0,
            end: text.len(),
        },
        style: TextStyle::PLAIN,
    }];
    fonts.lay_out_paragraph(
        Paragraph {
            text,
            styled_ranges: &styled_ranges,
            style,
        },
        u16::MAX,
    )
}

/// What the headers' Note Actions buttons did with a pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoteActionsPress {
    /// The event was a button's.
    pub taken: bool,
    /// A button looks different.
    pub redraw: bool,
    /// The note whose button the event pressed.
    pub pressed: Option<NoteId>,
}

const fn note_actions_part(number: usize) -> u64 {
    (number as u64).saturating_mul(PARTS_OF_A_HEADER) + 3
}

impl HeaderNote {
    const fn note_id(&self) -> NoteId {
        self.text.note
    }
}
