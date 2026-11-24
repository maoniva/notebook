//! PROTOTYPE. Shape A: the notes sidebar as functions that run once, on values in an arena with `Copy` handles.

use drawing::{Colour, DisplayItem};
use geometry::{Point, Rect, Size};
use interface_kit::Theme;
use text_layout::ParagraphStyle;

use crate::graph::{Derived, Reactive, Readable, derived, worker};
use crate::kit::{
    DrawContext, Edit, FieldColours, Insets, Length, Piece, Rows, Style, column, draw_label_centred, list, search_field, text,
};
use crate::library::{Library, ShownRows};

pub const THEME: Theme = Theme::LIGHT;
pub const ROW_HEIGHT: f32 = 56.0;
const PANEL: Colour = Colour::opaque(250, 249, 246);
const MARKED: Colour = Colour::opaque(229, 228, 225);
pub const BODY: ParagraphStyle = ParagraphStyle { font_size: 13, line_height: 18, weight: 400, bold_weight: 600 };
pub const TITLE: ParagraphStyle = ParagraphStyle { font_size: 13, line_height: 18, weight: 600, bold_weight: 700 };
const FIELD: FieldColours = FieldColours { fill: THEME.field_fill, ink: THEME.ink, placeholder: THEME.secondary_ink };

pub const ROW: Style = Style {
    centre_along: true,
    padding: Insets::sides(12.0, 0.0),
    gap: 2.0,
    width: Length::Fill,
    height: Length::Fill,
    fill_inset: Insets::sides(4.0, 1.0),
    corner_radius: 6.0,
    ..Style::DEFAULT
};

pub const SIDEBAR: Style = Style {
    width: Length::Px(300.0),
    height: Length::Fill,
    padding: Insets { left: 8.0, right: 8.0, top: 12.0, bottom: 0.0 },
    gap: 8.0,
    ..Style::DEFAULT
};

// --- The interface model and its reactive values -------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InterfaceModel {
    pub search_text: String,
    pub marked_note: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    SearchEdited(Edit),
    Mark(i64),
}

impl InterfaceModel {
    #[must_use]
    pub fn apply(&self, action: &Action) -> Self {
        let mut model = self.clone();
        match action {
            Action::SearchEdited(Edit::Insert(text)) => model.search_text.push_str(text),
            Action::SearchEdited(Edit::DeleteBack) => _ = model.search_text.pop(),
            Action::SearchEdited(Edit::Clear) => model.search_text.clear(),
            Action::Mark(note) => model.marked_note = Some(*note),
        }
        model
    }
}

/// One reactive value per field of the interface model, stamped by comparing after an action.
#[derive(Clone, Copy)]
pub struct ModelValues {
    pub search_text: Reactive<String>,
    pub marked_note: Reactive<Option<i64>>,
}

impl ModelValues {
    pub fn new(model: &InterfaceModel) -> Self {
        Self {
            search_text: Reactive::new("search text", model.search_text.clone()),
            marked_note: Reactive::new("marked note", model.marked_note),
        }
    }

    pub fn stamp(self, model: &InterfaceModel) {
        let InterfaceModel { search_text, marked_note } = model;
        self.search_text.set(search_text.clone());
        self.marked_note.set(*marked_note);
    }
}

// --- What the list shows ---------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowData {
    pub title: String,
    pub second_line: String,
}

impl Rows for ShownRows {
    type Key = i64;
    type Row = RowData;

    fn len(&self) -> usize {
        match self {
            Self::Notes(notes) => notes.0.len(),
            Self::Hits { hits, .. } => hits.0.len(),
            Self::Nothing => 0,
        }
    }

    fn row(&self, index: usize) -> Option<(i64, RowData)> {
        let (note, second_line) = match self {
            Self::Notes(notes) => {
                let note = notes.0.get(index)?;
                (note, day_words(note.day))
            }
            Self::Hits { notes, hits } => {
                let hit = hits.0.get(index)?;
                (notes.0.get(hit.note)?, hit.snippet.clone())
            }
            Self::Nothing => return None,
        };
        let title = note.preview.split(['.', '\n']).next().unwrap_or_default().to_owned();
        Some((note.note_row, RowData { title, second_line }))
    }
}

fn day_words(day: i64) -> String {
    let (year, month, day) = civil_from_days(day);
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{day} {} {year}", months[usize::try_from(month - 1).unwrap_or(0)])
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

// --- The screen ----------------------------------------------------------------------------------------------------

pub fn sidebar(model: ModelValues, library: Library) -> Piece<Action> {
    column((search_field(model.search_text, "Search", BODY, FIELD, Action::SearchEdited), note_list(model, library)))
        .named("sidebar")
        .style(SIDEBAR)
        .draw(sidebar_back)
}

pub fn sidebar_back(cx: &DrawContext, items: &mut Vec<DisplayItem>) {
    items.push(DisplayItem::FillRect { rect: Rect::new(Point::new(0.0, 0.0), cx.size), colour: PANEL });
    let hairline = Rect::new(Point::new(cx.size.width - 1.0, 0.0), Size::new(1.0, cx.size.height));
    items.push(DisplayItem::FillRect { rect: hairline, colour: THEME.pane_border });
}

pub fn shown_rows(model: ModelValues, library: Library) -> Derived<ShownRows> {
    let notes = {
        let library = library.clone();
        worker("all notes", || (), move |(), request| library.read_notes(request))
    };
    let shown = worker(
        "search input",
        move || (model.search_text.get(), notes.with(|notes| notes.latest().cloned())),
        move |(text, notes), request| match notes {
            None => request.answer(ShownRows::Nothing),
            Some(notes) if text.is_empty() => request.answer(ShownRows::Notes(notes)),
            Some(notes) => library.search(text, notes, request),
        },
    );
    derived("shown rows", move || shown.with(|shown| shown.latest().cloned().unwrap_or(ShownRows::Nothing)))
}

pub fn note_list(model: ModelValues, library: Library) -> Piece<Action> {
    let rows = shown_rows(model, library);
    let no_rows = derived("no rows", move || rows.with(|rows| rows.len() == 0));
    list(ROW_HEIGHT, rows, model.marked_note, note_row)
        .named("note list")
        .draw_from(no_rows, draw_no_notes)
}

pub fn draw_no_notes(no_rows: &bool, cx: &DrawContext, items: &mut Vec<DisplayItem>) {
    if *no_rows {
        draw_label_centred(items, "No notes", BODY, THEME.secondary_ink, cx.size.width, 24.0);
    }
}

pub fn note_row(note: i64, data: Reactive<RowData>, marked_note: Reactive<Option<i64>>) -> Piece<Action> {
    let marked = derived("row marked", move || marked_note.get() == Some(note));
    column((
        text(TITLE, THEME.ink, data.map(|row| row.title.clone())),
        text(BODY, THEME.secondary_ink, data.map(|row| row.second_line.clone())),
    ))
    .named("note row")
    .style(ROW)
    .fill_from(marked, row_fill)
    .draw(row_divider)
    .on_press(Action::Mark(note))
}

pub fn row_fill(marked: &bool, cx: &DrawContext) -> Option<Colour> {
    if *marked {
        Some(MARKED)
    } else if cx.hovered() {
        Some(THEME.hovered_fill)
    } else {
        None
    }
}

pub fn row_divider(cx: &DrawContext, items: &mut Vec<DisplayItem>) {
    let divider = Rect::new(Point::new(12.0, cx.size.height - 1.0), Size::new(cx.size.width - 24.0, 1.0));
    items.push(DisplayItem::FillRect { rect: divider, colour: THEME.divider });
}
