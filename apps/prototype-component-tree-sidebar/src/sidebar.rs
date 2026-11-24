//! PROTOTYPE. The notes sidebar as components: a search field over the note list, the way the app would write it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use drawing::{Colour, DisplayItem};
use geometry::{Point, Rect, Size};
use host_contract::{Key, KeyEvent, KeyState, NamedKey, PointerEvent, PointerPhase, ScrollDelta, ScrollEvent};
use interface_kit::Theme;
use taffy::prelude::{auto, length};
use taffy::{FlexDirection, Style};
use text_layout::{Paragraph, ParagraphLayout, ParagraphStyle, TextColours};

use crate::library::{Library, Notes, ShownRows};
use crate::reactive::{Derived, Reactive, Worker};
use crate::tree::{Component, DrawContext, FONTS, Node};

const THEME: Theme = Theme::LIGHT;
const ROW_HEIGHT: f32 = 56.0;
const PANEL: Colour = Colour::opaque(250, 249, 246);
const MARKED: Colour = Colour::opaque(229, 228, 225);
const BODY: ParagraphStyle = ParagraphStyle { font_size: 13, line_height: 18, weight: 400, bold_weight: 600 };
const TITLE: ParagraphStyle = ParagraphStyle { font_size: 13, line_height: 18, weight: 600, bold_weight: 700 };

// --- The interface model and its reactive values -------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InterfaceModel {
    pub search_text: String,
    pub marked_note: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Type(String),
    DeleteBack,
    ClearSearch,
    Mark(i64),
}

impl InterfaceModel {
    #[must_use]
    pub fn apply(&self, action: &Action) -> Self {
        let mut model = self.clone();
        match action {
            Action::Type(text) => model.search_text.push_str(text),
            Action::DeleteBack => _ = model.search_text.pop(),
            Action::ClearSearch => model.search_text.clear(),
            Action::Mark(note) => model.marked_note = Some(*note),
        }
        model
    }
}

/// One reactive value per field of the interface model, stamped by comparing after an action.
#[derive(Clone)]
pub struct ModelValues {
    pub search_text: Reactive<String>,
    pub marked_note: Reactive<Option<i64>>,
}

impl ModelValues {
    pub fn new(model: &InterfaceModel) -> Self {
        Self { search_text: Reactive::new(model.search_text.clone()), marked_note: Reactive::new(model.marked_note) }
    }

    pub fn stamp(&self, model: &InterfaceModel) {
        let InterfaceModel { search_text, marked_note } = model;
        self.search_text.set(search_text.clone());
        self.marked_note.set(*marked_note);
    }
}

pub type Actions = Rc<RefCell<Vec<Action>>>;

// --- What the list shows ---------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowData {
    pub note_row: i64,
    pub title: String,
    pub second_line: String,
}

impl ShownRows {
    fn len(&self) -> usize {
        match self {
            Self::Notes(notes) => notes.0.len(),
            Self::Hits { hits, .. } => hits.0.len(),
            Self::Nothing => 0,
        }
    }

    fn row(&self, index: usize) -> Option<RowData> {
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
        Some(RowData { note_row: note.note_row, title, second_line })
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

// --- Components --------------------------------------------------------------------------------------------------

/// One line of text that measures itself, laid out again only when its text changes.
pub struct Text {
    laid_out: Derived<Rc<ParagraphLayout>>,
    ink: Colour,
}

impl Text {
    pub fn new(style: ParagraphStyle, ink: Colour, text: impl Fn() -> String + 'static) -> Rc<Node> {
        let laid_out = Derived::new("text layout", move || {
            let text = text();
            Rc::new(FONTS.with(|fonts| fonts.borrow_mut().lay_out_paragraph(Paragraph::plain(&text, style), u16::MAX)))
        });
        Node::of(Self { laid_out, ink })
    }
}

impl Component for Text {
    fn name(&self) -> &'static str {
        "text"
    }

    fn style(&self) -> Style {
        Style { flex_shrink: 1.0, min_size: taffy::Size { width: length(0.0), height: auto() }, ..Style::DEFAULT }
    }

    fn measure(&self, _: taffy::Size<Option<f32>>, _: taffy::Size<taffy::AvailableSpace>) -> Option<Size> {
        self.laid_out.with(|layout| Some(Size::new(layout.width().ceil(), layout.height() as f32)))
    }

    fn measure_stamp(&self) -> u64 {
        self.laid_out.changed_at()
    }

    fn clips(&self) -> bool {
        true
    }

    fn draw(&self, _: &DrawContext<'_>, items: &mut Vec<DisplayItem>) {
        let mut list = drawing::DisplayList::new();
        let colours = TextColours { ink: self.ink, highlight: THEME.label_highlight };
        self.laid_out.with(|layout| layout.draw(Point::new(0.0, 0.0), colours, &mut list));
        items.extend(list.items().iter().cloned());
    }
}

pub struct SearchField {
    text: Reactive<String>,
    actions: Actions,
    laid_out: Derived<Rc<ParagraphLayout>>,
}

impl SearchField {
    pub fn new(text: Reactive<String>, actions: Actions) -> Rc<Node> {
        let shown = text.clone();
        let laid_out = Derived::new("search text layout", move || {
            let text = shown.get();
            let text = if text.is_empty() { "Search".to_owned() } else { text };
            Rc::new(FONTS.with(|fonts| fonts.borrow_mut().lay_out_paragraph(Paragraph::plain(&text, BODY), u16::MAX)))
        });
        Node::of(Self { text, actions, laid_out })
    }
}

impl Component for SearchField {
    fn name(&self) -> &'static str {
        "search field"
    }

    fn style(&self) -> Style {
        Style { size: taffy::Size { width: auto(), height: length(28.0) }, flex_shrink: 0.0, ..Style::DEFAULT }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn draw(&self, cx: &DrawContext<'_>, items: &mut Vec<DisplayItem>) {
        let rect = Rect::new(Point::new(0.0, 0.0), cx.size);
        items.push(DisplayItem::FillRoundedRect { rect, corner_radius: 6.0, colour: THEME.field_fill });
        let empty = self.text.with(String::is_empty);
        let ink = if empty { THEME.secondary_ink } else { THEME.ink };
        let mut list = drawing::DisplayList::new();
        let top = ((cx.size.height - 18.0) / 2.0).round();
        let width = self.laid_out.with(|layout| {
            layout.draw(Point::new(10.0, top), TextColours { ink, highlight: THEME.label_highlight }, &mut list);
            layout.width()
        });
        items.extend(list.items().iter().cloned());
        if cx.focused() {
            let caret_left = if empty { 10.0 } else { (10.0 + width).round() };
            let caret = Rect::new(Point::new(caret_left, top), Size::new(1.0, 18.0));
            items.push(DisplayItem::FillRect { rect: caret, colour: THEME.ink });
        }
    }

    fn key(&self, event: &KeyEvent) -> bool {
        if event.state != KeyState::Pressed {
            return false;
        }
        let action = match (&event.key, &event.text) {
            (Key::Named(NamedKey::Backspace), _) => Action::DeleteBack,
            (Key::Named(NamedKey::Escape), _) => Action::ClearSearch,
            (_, Some(text)) if !text.chars().any(char::is_control) => Action::Type(text.clone()),
            _ => return false,
        };
        self.actions.borrow_mut().push(action);
        true
    }
}

pub struct NoteRow {
    data: Reactive<RowData>,
    marked: Derived<bool>,
    marked_note: Reactive<Option<i64>>,
    actions: Actions,
    children: Vec<Rc<Node>>,
}

impl NoteRow {
    pub fn new(data: RowData, marked_note: &Reactive<Option<i64>>, actions: &Actions) -> (Rc<Node>, Rc<Self>) {
        let data = Reactive::new(data);
        let marked = {
            let (data, marked_note) = (data.clone(), marked_note.clone());
            Derived::new("row marked", move || marked_note.get() == Some(data.with(|data| data.note_row)))
        };
        let title = {
            let data = data.clone();
            Text::new(TITLE, THEME.ink, move || data.with(|data| data.title.clone()))
        };
        let second_line = {
            let data = data.clone();
            Text::new(BODY, THEME.secondary_ink, move || data.with(|data| data.second_line.clone()))
        };
        let row = Rc::new(Self { data, marked, marked_note: marked_note.clone(), actions: Rc::clone(actions), children: vec![title, second_line] });
        (Node::new(Rc::clone(&row) as Rc<dyn Component>), row)
    }
}

impl Component for NoteRow {
    fn name(&self) -> &'static str {
        "note row"
    }

    fn style(&self) -> Style {
        Style {
            flex_direction: FlexDirection::Column,
            justify_content: taffy::JustifyContent::CENTER,
            padding: taffy::Rect { left: length(12.0), right: length(12.0), top: length(0.0), bottom: length(0.0) },
            gap: taffy::Size { width: length(0.0), height: length(2.0) },
            size: taffy::Size { width: taffy::Dimension::percent(1.0), height: taffy::Dimension::percent(1.0) },
            ..Style::DEFAULT
        }
    }

    fn children(&self) -> Vec<Rc<Node>> {
        self.children.clone()
    }

    fn draw(&self, cx: &DrawContext<'_>, items: &mut Vec<DisplayItem>) {
        let marked = if std::env::var_os("PROTOTYPE_MISS_A_READ").is_some() {
            self.marked_note.get_untracked() == Some(self.data.get_untracked().note_row)
        } else {
            self.marked.get()
        };
        let fill = if marked {
            Some(MARKED)
        } else if cx.hovered() {
            Some(THEME.hovered_fill)
        } else {
            None
        };
        if let Some(colour) = fill {
            let rect = Rect::new(Point::new(4.0, 1.0), Size::new(cx.size.width - 8.0, cx.size.height - 2.0));
            items.push(DisplayItem::FillRoundedRect { rect, corner_radius: 6.0, colour });
        }
        let divider = Rect::new(Point::new(12.0, cx.size.height - 1.0), Size::new(cx.size.width - 24.0, 1.0));
        items.push(DisplayItem::FillRect { rect: divider, colour: THEME.divider });
    }

    fn pointer(&self, event: &PointerEvent, _: Point) -> bool {
        if event.phase != PointerPhase::Down {
            return false;
        }
        self.actions.borrow_mut().push(Action::Mark(self.data.get_untracked().note_row));
        true
    }
}

impl NoteRow {
    fn show(&self, data: RowData) {
        self.data.set(data);
    }
}

pub struct NoteList {
    rows: Derived<ShownRows>,
    rows_empty: Derived<bool>,
    offset: Reactive<f32>,
    marked_note: Reactive<Option<i64>>,
    actions: Actions,
    row_nodes: RefCell<HashMap<i64, (Rc<Node>, Rc<NoteRow>)>>,
    height: std::cell::Cell<f32>,
}

impl NoteList {
    pub fn new(model: &ModelValues, library: &Library, actions: &Actions) -> Rc<Node> {
        let notes: Rc<Worker<Notes>> = Rc::new({
            let library = library.clone();
            Worker::new("all notes", || (), move |(), request| library.read_notes(request))
        });
        let shown: Rc<Worker<ShownRows>> = Rc::new({
            let (library, search_text) = (library.clone(), model.search_text.clone());
            Worker::new(
                "search input",
                move || (search_text.get(), notes.with(|notes| notes.latest().cloned())),
                move |(text, notes), request| match notes {
                    None => request.answer(ShownRows::Nothing),
                    Some(notes) if text.is_empty() => request.answer(ShownRows::Notes(notes)),
                    Some(notes) => library.search(text, notes, request),
                },
            )
        });
        let rows = Derived::new("shown rows", move || shown.with(|shown| shown.latest().cloned().unwrap_or(ShownRows::Nothing)));
        let rows_empty = {
            let rows = rows.clone();
            Derived::new("no rows", move || rows.with(|rows| rows.len() == 0))
        };
        Node::of(Self {
            rows,
            rows_empty,
            offset: Reactive::new(0.0),
            marked_note: model.marked_note.clone(),
            actions: Rc::clone(actions),
            row_nodes: RefCell::new(HashMap::new()),
            height: std::cell::Cell::new(0.0),
        })
    }
}

impl Component for NoteList {
    fn name(&self) -> &'static str {
        "note list"
    }

    fn style(&self) -> Style {
        Style { flex_grow: 1.0, min_size: taffy::Size { width: auto(), height: length(0.0) }, ..Style::DEFAULT }
    }

    fn clips(&self) -> bool {
        true
    }

    fn placed_children(&self, size: Size) -> Vec<(Rc<Node>, Rect)> {
        self.height.set(size.height);
        let rows = self.rows.get();
        let most = (rows.len() as f32 * ROW_HEIGHT - size.height).max(0.0);
        let offset = self.offset.get_untracked().clamp(0.0, most);
        let first = (offset / ROW_HEIGHT).floor() as usize;
        let last = (((offset + size.height) / ROW_HEIGHT).ceil() as usize).min(rows.len());
        let mut kept = HashMap::new();
        let mut placed = Vec::new();
        let mut row_nodes = self.row_nodes.borrow_mut();
        for index in first..last {
            let Some(data) = rows.row(index) else { continue };
            let note_row = data.note_row;
            let (node, row) = match row_nodes.remove(&note_row) {
                Some((node, row)) => {
                    row.show(data);
                    (node, row)
                }
                None => NoteRow::new(data, &self.marked_note, &self.actions),
            };
            let top = index as f32 * ROW_HEIGHT - offset;
            placed.push((Rc::clone(&node), Rect::new(Point::new(0.0, top), Size::new(size.width, ROW_HEIGHT))));
            kept.insert(note_row, (node, row));
        }
        *row_nodes = kept;
        placed
    }

    fn draw(&self, cx: &DrawContext<'_>, items: &mut Vec<DisplayItem>) {
        if self.rows_empty.get() {
            let mut list = drawing::DisplayList::new();
            let layout = FONTS.with(|fonts| fonts.borrow_mut().lay_out_paragraph(Paragraph::plain("No notes", BODY), u16::MAX));
            let left = ((cx.size.width - layout.width()) / 2.0).round();
            layout.draw(Point::new(left, 24.0), TextColours { ink: THEME.secondary_ink, highlight: THEME.label_highlight }, &mut list);
            items.extend(list.items().iter().cloned());
        }
    }

    fn scroll(&self, event: &ScrollEvent) -> bool {
        let by = match event.delta {
            ScrollDelta::Lines(lines) => lines.y * 40.0,
            ScrollDelta::Pixels(pixels) => pixels.y,
        };
        let most = (self.rows.with(ShownRows::len) as f32 * ROW_HEIGHT - self.height.get()).max(0.0);
        self.offset.set((self.offset.get_untracked() + by).clamp(0.0, most));
        true
    }
}

pub struct Sidebar {
    children: Vec<Rc<Node>>,
}

impl Sidebar {
    pub fn new(model: &ModelValues, library: &Library, actions: &Actions) -> Rc<Node> {
        let field = SearchField::new(model.search_text.clone(), Rc::clone(actions));
        let list = NoteList::new(model, library, actions);
        Node::of(Self { children: vec![field, list] })
    }
}

impl Component for Sidebar {
    fn name(&self) -> &'static str {
        "sidebar"
    }

    fn style(&self) -> Style {
        Style {
            flex_direction: FlexDirection::Column,
            size: taffy::Size { width: length(300.0), height: taffy::Dimension::percent(1.0) },
            padding: taffy::Rect { left: length(8.0), right: length(8.0), top: length(12.0), bottom: length(0.0) },
            gap: taffy::Size { width: length(0.0), height: length(8.0) },
            ..Style::DEFAULT
        }
    }

    fn children(&self) -> Vec<Rc<Node>> {
        self.children.clone()
    }

    fn draw(&self, cx: &DrawContext<'_>, items: &mut Vec<DisplayItem>) {
        items.push(DisplayItem::FillRect { rect: Rect::new(Point::new(0.0, 0.0), cx.size), colour: PANEL });
        let hairline = Rect::new(Point::new(cx.size.width - 1.0, 0.0), Size::new(1.0, cx.size.height));
        items.push(DisplayItem::FillRect { rect: hairline, colour: THEME.pane_border });
    }
}
