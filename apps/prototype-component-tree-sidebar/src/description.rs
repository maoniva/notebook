//! PROTOTYPE, the second shape: a function rebuilds a light description of the sidebar every frame, Taffy lays it
//! out anew, and a drawing is kept per key while what it draws from compares equal. No reactive values.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use drawing::{Colour, DisplayItem};
use geometry::{Point, Rect, Size};
use interface_kit::Theme;
use taffy::prelude::{auto, length};
use taffy::{AvailableSpace, FlexDirection, NodeId, Style, TaffyTree};
use text_layout::{Paragraph, ParagraphLayout, ParagraphStyle, TextColours};

use crate::tree::FONTS;

const THEME: Theme = Theme::LIGHT;
const ROW_HEIGHT: f32 = 56.0;
const BODY: ParagraphStyle = ParagraphStyle { font_size: 13, line_height: 18, weight: 400, bold_weight: 600 };
const TITLE: ParagraphStyle = ParagraphStyle { font_size: 13, line_height: 18, weight: 600, bold_weight: 700 };

/// What an element draws from: the drawing is kept while this compares equal.
#[derive(Clone, Debug, PartialEq)]
enum Look {
    Panel,
    Field { text: String, focused: bool },
    Row { marked: bool, hovered: bool },
    Text { text: String, style: ParagraphStyle, ink: Colour },
    Nothing,
}

struct El {
    key: u64,
    style: Style,
    look: Look,
    children: Vec<El>,
}

fn el(key: u64, style: Style, look: Look, children: Vec<El>) -> El {
    El { key, style, look, children }
}

pub struct ViewState<'a> {
    pub search_text: &'a str,
    pub focused: bool,
    pub rows: &'a [(i64, String, String)],
    pub offset: f32,
    pub hovered: Option<i64>,
    pub marked: Option<i64>,
}

/// The sidebar as the app would write it in this shape.
fn sidebar(state: &ViewState<'_>, height: f32) -> El {
    let first = (state.offset / ROW_HEIGHT).floor() as usize;
    let last = (((state.offset + height) / ROW_HEIGHT).ceil() as usize).min(state.rows.len());
    let rows = state.rows[first.min(last)..last]
        .iter()
        .map(|(note, title, second)| {
            let key = u64::try_from(*note).unwrap_or(0) << 8;
            let row_style = Style {
                flex_direction: FlexDirection::Column,
                justify_content: taffy::JustifyContent::CENTER,
                padding: taffy::Rect { left: length(12.0), right: length(12.0), top: length(0.0), bottom: length(0.0) },
                size: taffy::Size { width: taffy::Dimension::percent(1.0), height: length(ROW_HEIGHT) },
                flex_shrink: 0.0,
                ..Style::DEFAULT
            };
            let look = Look::Row { marked: state.marked == Some(*note), hovered: state.hovered == Some(*note) };
            el(key, row_style, look, vec![text(key + 1, title, TITLE, THEME.ink), text(key + 2, second, BODY, THEME.secondary_ink)])
        })
        .collect();
    let list_style = Style {
        flex_grow: 1.0,
        flex_direction: FlexDirection::Column,
        padding: taffy::Rect { left: length(0.0), right: length(0.0), top: length(-(state.offset % ROW_HEIGHT)), bottom: length(0.0) },
        min_size: taffy::Size { width: auto(), height: length(0.0) },
        ..Style::DEFAULT
    };
    let field_style = Style { size: taffy::Size { width: auto(), height: length(28.0) }, flex_shrink: 0.0, ..Style::DEFAULT };
    let field = Look::Field { text: state.search_text.to_owned(), focused: state.focused };
    let panel_style = Style {
        flex_direction: FlexDirection::Column,
        size: taffy::Size { width: length(300.0), height: taffy::Dimension::percent(1.0) },
        padding: taffy::Rect { left: length(8.0), right: length(8.0), top: length(12.0), bottom: length(0.0) },
        gap: taffy::Size { width: length(0.0), height: length(8.0) },
        ..Style::DEFAULT
    };
    el(1, panel_style, Look::Panel, vec![el(2, field_style, field, Vec::new()), el(3, list_style, Look::Nothing, rows)])
}

fn text(key: u64, text: &str, style: ParagraphStyle, ink: Colour) -> El {
    let leaf = Style { flex_shrink: 1.0, min_size: taffy::Size { width: length(0.0), height: auto() }, ..Style::DEFAULT };
    el(key, leaf, Look::Text { text: text.to_owned(), style, ink }, Vec::new())
}

/// What the kit keeps between frames in this shape: text layouts by text, and drawings by key.
#[derive(Default)]
pub struct Kept {
    layouts: HashMap<(String, ParagraphStyle), Rc<ParagraphLayout>>,
    drawings: HashMap<u64, (Look, Size, Rc<Vec<DisplayItem>>)>,
    pub drawn: usize,
}

fn lay_out_text(kept: &mut Kept, text: &str, style: ParagraphStyle) -> Rc<ParagraphLayout> {
    let key = (text.to_owned(), style);
    Rc::clone(kept.layouts.entry(key).or_insert_with(|| {
        Rc::new(FONTS.with(|fonts| fonts.borrow_mut().lay_out_paragraph(Paragraph::plain(text, style), u16::MAX)))
    }))
}

fn add(taffy: &mut TaffyTree<Look>, element: &El) -> NodeId {
    let children: Vec<NodeId> = element.children.iter().map(|child| add(taffy, child)).collect();
    let id = taffy.new_with_children(element.style.clone(), &children).expect("node");
    if matches!(element.look, Look::Text { .. }) {
        taffy.set_node_context(id, Some(element.look.clone())).expect("context");
    }
    id
}

fn draw(kept: &mut Kept, taffy: &TaffyTree<Look>, element: &El, id: NodeId, at: Point, list: &mut Vec<DisplayItem>, seen: &mut Vec<u64>) {
    let layout = taffy.layout(id).expect("layout");
    let size = Size::new(layout.size.width, layout.size.height);
    let at = Point::new(at.x + layout.location.x, at.y + layout.location.y);
    seen.push(element.key);
    let fresh = kept.drawings.get(&element.key).is_some_and(|(look, kept_size, _)| *look == element.look && *kept_size == size);
    if !fresh {
        let items = draw_look(kept, &element.look, size);
        kept.drawings.insert(element.key, (element.look.clone(), size, Rc::new(items)));
        kept.drawn += 1;
    }
    let (_, _, items) = &kept.drawings[&element.key];
    list.extend(items.iter().map(|item| crate::group::moved(item, geometry::Vector::new(at.x, at.y))));
    let children: Vec<NodeId> = taffy.children(id).expect("children");
    for (child, child_id) in element.children.iter().zip(children) {
        draw(kept, taffy, child, child_id, at, list, seen);
    }
}

fn draw_look(kept: &mut Kept, look: &Look, size: Size) -> Vec<DisplayItem> {
    let mut items = Vec::new();
    match look {
        Look::Panel => items.push(DisplayItem::FillRect { rect: Rect::new(Point::new(0.0, 0.0), size), colour: Colour::opaque(250, 249, 246) }),
        Look::Field { text, focused } => {
            items.push(DisplayItem::FillRoundedRect { rect: Rect::new(Point::new(0.0, 0.0), size), corner_radius: 6.0, colour: THEME.field_fill });
            let layout = lay_out_text(kept, if text.is_empty() { "Search" } else { text }, BODY);
            let mut list = drawing::DisplayList::new();
            layout.draw(Point::new(10.0, 5.0), TextColours { ink: THEME.ink, highlight: THEME.label_highlight }, &mut list);
            items.extend(list.items().iter().cloned());
            if *focused {
                let caret = Rect::new(Point::new(10.0 + layout.width(), 5.0), Size::new(1.0, 18.0));
                items.push(DisplayItem::FillRect { rect: caret, colour: THEME.ink });
            }
        }
        Look::Row { marked, hovered } => {
            if *marked || *hovered {
                let rect = Rect::new(Point::new(4.0, 1.0), Size::new(size.width - 8.0, size.height - 2.0));
                items.push(DisplayItem::FillRoundedRect { rect, corner_radius: 6.0, colour: THEME.hovered_fill });
            }
        }
        Look::Text { text, style, ink } => {
            let layout = lay_out_text(kept, text, *style);
            let mut list = drawing::DisplayList::new();
            layout.draw(Point::new(0.0, 0.0), TextColours { ink: *ink, highlight: THEME.label_highlight }, &mut list);
            items.extend(list.items().iter().cloned());
        }
        Look::Nothing => {}
    }
    items
}

/// Builds, lays out and draws one frame in this shape; gives (describe, layout, draw) times.
pub fn frame(kept: &mut Kept, state: &ViewState<'_>, size: Size) -> (Duration, Duration, Duration, Vec<DisplayItem>) {
    let started = Instant::now();
    let root = sidebar(state, size.height);
    let described = Instant::now();
    let mut taffy: TaffyTree<Look> = TaffyTree::new();
    let id = add(&mut taffy, &root);
    let available = taffy::Size { width: AvailableSpace::Definite(size.width), height: AvailableSpace::Definite(size.height) };
    let layouts = &mut kept.layouts;
    taffy
        .compute_layout_with_measure(id, available, |inputs, _, look, style| {
            taffy::compute_leaf_layout(inputs, style, |_, _| 0.0, |_, _| match look {
                Some(Look::Text { text, style, .. }) => {
                    let key = (text.clone(), *style);
                    let layout = layouts.entry(key).or_insert_with(|| {
                        Rc::new(FONTS.with(|fonts| fonts.borrow_mut().lay_out_paragraph(Paragraph::plain(text, *style), u16::MAX)))
                    });
                    taffy::Size { width: layout.width().ceil(), height: layout.height() as f32 }
                }
                _ => taffy::Size::ZERO,
            })
        })
        .expect("layout");
    let laid_out = Instant::now();
    let mut list = Vec::new();
    let mut seen = Vec::new();
    draw(kept, &taffy, &root, id, Point::new(0.0, 0.0), &mut list, &mut seen);
    kept.drawings.retain(|key, _| seen.contains(key));
    (described - started, laid_out - described, laid_out.elapsed(), list)
}
