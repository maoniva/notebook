use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, whole_pixels_at_most};
use interface_kit::{Picture, PictureStep};
use text_layout::{Fonts, Paragraph, ParagraphStyle, TextColours};

use super::{NotebookSwitcher, Shown, SwitcherPlace, counted_words};
use crate::note_list::STRIP_TRAILING_GUTTER;

/// How far in the title starts from the notes sidebar's leading edge, and keeps from its trailing gutter.
pub(crate) const SIDE_ROOM: f32 = 24.0;
/// How far below the covered top the header's band starts.
const BELOW_COVERED_TOP: f32 = 2.0;
/// How far below the band's top the title starts at its whole size.
const TITLE_TOP: f32 = 14.0;
/// How far below the title the count starts, at its whole size.
const COUNT_GAP: f32 = 1.0;
/// The room below the count, at its whole size.
const COUNT_ROOM_BELOW: f32 = 6.0;
/// The room the band keeps below what it holds.
const BAND_ROOM_BELOW: f32 = 5.0;
/// How far below the band the paper behind it fades out.
const BACKDROP_BEYOND: f32 = 26.0;
/// The share of the backdrop's depth that is wholly paper before it fades.
const BACKDROP_SOLID_SHARE: f32 = 0.55;
/// How far the note list scrolls for the backdrop to come in whole.
const BACKDROP_IN_OVER: f64 = 24.0;
/// How far the note list scrolls for every 1 the title shrinks by.
const SHRINKS_OVER: f64 = 220.0;
/// The least share of its size the title shrinks to.
const LEAST_SCALE: f64 = 0.62;
/// How far the note list scrolls before the count starts to fade, and over how far it fades.
const COUNT_FADES_FROM: f64 = 30.0;
const COUNT_FADES_OVER: f64 = 60.0;
/// The gap between the name and its chevron, and the chevron's size, at the whole size.
const CHEVRON_GAP: f32 = 4.0;
const CHEVRON_SIZE: f32 = 15.0;
/// How far below the title's middle the chevron's middle lies, at the whole size.
const CHEVRON_DROP: f32 = 3.0;
const TITLE: ParagraphStyle = ParagraphStyle {
    font_size: 32,
    line_height: 38,
    weight: 700,
    bold_weight: 800,
};
const COUNT: ParagraphStyle = ParagraphStyle {
    font_size: 13,
    line_height: 16,
    weight: 400,
    bold_weight: 600,
};
const CHEVRON_DOWN: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(5.0, 8.5),
        PictureStep::LineTo(12.0, 15.5),
        PictureStep::LineTo(19.0, 8.5),
    ],
};

/// Where the notebook's title lies on a phone's strip, as [`SwitcherPlace`] says for the capsule, and how far the
/// note list under it has scrolled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitlePlace<'a> {
    /// What the capsule's place says: the sidebar's content, what shows, the room for a menu, the name and the count.
    pub switcher: SwitcherPlace<'a>,
    /// How far down the platform covers the app area, as the status bar does.
    pub covered_top: f32,
    /// How far the note list has scrolled from its start.
    pub scrolled: f64,
}

/// How the title is drawn, beside the capsule's words: its share of its whole size, the count's opacity and the
/// paper behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TitleLook {
    count_top: f32,
    count_opacity: u8,
    chevron: Rect,
    backdrop_bottom: f32,
    backdrop_opacity: u8,
}

impl NotebookSwitcher {
    /// Puts it at the top of the notes sidebar as a phone's strip shows it, as the notebook's name in large type over
    /// its count, which shrink towards 0.62 of their size and fade as the note list scrolls under them over paper that
    /// comes in behind them. A press on the name opens the same menu as the capsule's.
    pub fn place_as_title(&mut self, place: TitlePlace<'_>, fonts: &mut Fonts) {
        let switcher = place.switcher;
        let content = switcher.content;
        let scrolled = place.scrolled.max(0.0);
        let scale = title_scale(scrolled);
        let scaled = |length: f32| geometry::pixels_from_f64(f64::from(length) * scale);
        let band_top = content.origin.y + place.covered_top + BELOW_COVERED_TOP;
        let left = content.origin.x + SIDE_ROOM;
        let room = content.size.width - STRIP_TRAILING_GUTTER - SIDE_ROOM * 2.0;
        let title_style = scaled_style(TITLE, scale);
        let chevron_size = scaled(CHEVRON_SIZE);
        let name_room = room - scaled(CHEVRON_GAP) - chevron_size;
        let name_width = u16::try_from(whole_pixels_at_most(name_room).max(1)).unwrap_or(1);
        let words = (switcher.name.to_owned(), counted_words(switcher.counted));
        let name = interface_kit::cut_to_width(fonts, &words.0, title_style, name_width);
        let count = fonts.lay_out_paragraph(
            Paragraph::plain(&words.1, scaled_style(COUNT, scale)),
            u16::MAX,
        );
        let title_top = band_top + scaled(TITLE_TOP);
        let title_height = f32::from(title_style.line_height);
        let chevron = Rect::new(
            Point::new(
                left + name.width() + scaled(CHEVRON_GAP),
                (title_top + title_height / 2.0 + scaled(CHEVRON_DROP) - chevron_size / 2.0).round(),
            ),
            Size::new(chevron_size, chevron_size),
        );
        let rect = Rect::new(
            Point::new(left, title_top),
            Size::new(chevron.origin.x + chevron_size - left, title_height),
        );
        let count_top = title_top + title_height + scaled(COUNT_GAP);
        let band_bottom = count_top
            + scaled(f32::from(COUNT.line_height) + COUNT_ROOM_BELOW)
            + BAND_ROOM_BELOW;
        self.shown = Some(Shown {
            rect,
            visible: switcher.shown,
            within: switcher.within,
            words,
            name,
            count,
            title: Some(TitleLook {
                count_top,
                count_opacity: share_as_opacity(
                    1.0 - (scrolled - COUNT_FADES_FROM) / COUNT_FADES_OVER,
                ),
                chevron,
                backdrop_bottom: band_bottom + BACKDROP_BEYOND,
                backdrop_opacity: share_as_opacity(scrolled / BACKDROP_IN_OVER),
            }),
        });
    }

    pub(super) fn draw_title(
        &self,
        (shown, look): (&Shown, TitleLook),
        paper: Colour,
        items: &mut DisplayList,
    ) {
        let theme = &self.theme;
        draw_backdrop(shown.visible, (look.backdrop_bottom, look.backdrop_opacity), paper, items);
        let ink = |ink| TextColours {
            ink,
            highlight: theme.label_highlight,
        };
        let title_ink = if self.menu_is_open() {
            theme.secondary_ink
        } else {
            theme.ink
        };
        shown.name.draw(shown.rect.origin, ink(title_ink), items);
        CHEVRON_DOWN.draw(look.chevron, theme.secondary_ink, items);
        let mut count = DisplayList::new();
        shown.count.draw(
            Point::new(shown.rect.origin.x, look.count_top.round()),
            ink(theme.secondary_ink),
            &mut count,
        );
        match look.count_opacity {
            0 => {}
            u8::MAX => {
                for item in count.items() {
                    items.push(item.clone());
                }
            }
            opacity => items.push(DisplayItem::Faded {
                opacity,
                items: count,
            }),
        }
    }
}

fn draw_backdrop(visible: Rect, (bottom, opacity): (f32, u8), paper: Colour, items: &mut DisplayList) {
    if opacity == 0 {
        return;
    }
    let top = visible.origin.y;
    let solid = (bottom - top) * BACKDROP_SOLID_SHARE;
    let paper_at = |share: f32| Colour {
        alpha: share_as_opacity(f64::from(share) * f64::from(opacity) / 255.0)
            .min(paper.alpha),
        ..paper
    };
    items.push(DisplayItem::FillRect {
        rect: Rect::new(visible.origin, Size::new(visible.size.width, solid.round())),
        colour: paper_at(1.0),
    });
    let fading_top = top + solid.round();
    let rows = whole_pixels_at_most(bottom - fading_top).max(0);
    for row in 0..rows {
        let share = 1.0 - (geometry::pixels_from_whole(row) + 0.5) / (bottom - fading_top);
        items.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(visible.origin.x, fading_top + geometry::pixels_from_whole(row)),
                Size::new(visible.size.width, 1.0),
            ),
            colour: paper_at(share),
        });
    }
}

/// The share of its whole size the notebook's title on a phone's strip is drawn at, while the note list under it has
/// scrolled `scrolled` from its start.
#[must_use]
pub fn title_scale(scrolled: f64) -> f64 {
    (1.0 - scrolled.max(0.0) / SHRINKS_OVER).max(LEAST_SCALE)
}

fn scaled_style(style: ParagraphStyle, scale: f64) -> ParagraphStyle {
    let scaled = |size: u16| u16::try_from(geometry::whole_pixels_nearest(f64::from(size) * scale)).unwrap_or(size);
    ParagraphStyle {
        font_size: scaled(style.font_size),
        line_height: scaled(style.line_height),
        ..style
    }
}

fn share_as_opacity(share: f64) -> u8 {
    u8::try_from(geometry::whole_pixels_nearest(share.clamp(0.0, 1.0) * 255.0)).unwrap_or(u8::MAX)
}
