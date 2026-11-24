use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, pixels_from_whole_u32, whole_pixels_at_most};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlStates, Role, Theme,
};
use notebook_sync_contract::SyncStatus;
use text_layout::{Fonts, Paragraph, ParagraphLayout, TextColours};

use crate::theme::{SYNC_STATUS_LEFT_ROOM, SYNC_STATUS_ROOM_BELOW};

/// The sync status line's id.
pub const SYNC_STATUS_LINE: ControlId = ControlId::new("sync status", 0);

const LABEL: &str = "Sync Status";

/// The words the notes sidebar shows for `status`, with typographic punctuation.
#[must_use]
pub const fn sync_status_words(status: SyncStatus) -> &'static str {
    match status {
        SyncStatus::Offline => "Offline \u{2013} changes will sync when you\u{2019}re connected",
        SyncStatus::Unavailable => "Sync unavailable",
        SyncStatus::Syncing => "Syncing\u{2026}",
        SyncStatus::SomeUnreadable => "Some changes couldn\u{2019}t be read",
        SyncStatus::NewerFormat => {
            "Some changes couldn\u{2019}t be read. Update the app to see them."
        }
        SyncStatus::UpToDate => "Up to date",
    }
}

/// Where the sync status line lies and what it says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SyncStatusPlace {
    /// Where the notes sidebar's content is laid out, at its whole width.
    pub content: Rect,
    /// The part of the app area the sidebar covers now.
    pub shown: Rect,
    /// The newest sync status, or `None` on a device that syncs nothing or was told none yet.
    pub status: Option<SyncStatus>,
    /// On a phone's strip, where its foot lies ([`NotesSidebarOnStrip::foot`](crate::NotesSidebarOnStrip::foot)):
    /// the line then sits above the foot, as wide as it, in place of at the sidebar's very foot.
    pub strip_foot: Option<Rect>,
}

#[derive(Clone, Debug, PartialEq)]
struct Shown {
    rect: Rect,
    text_width: u16,
    visible: Rect,
    status: SyncStatus,
    laid_out: ParagraphLayout,
}

/// The line at the very foot of the notes sidebar, below the notebook switcher, that says how sync stands, in the
/// secondary ink. It shows nothing on a device that syncs nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct SyncStatusLine {
    theme: Theme,
    shown: Option<Shown>,
}

impl SyncStatusLine {
    /// A line in `theme`, placed nowhere.
    #[must_use]
    pub const fn new(theme: Theme) -> Self {
        Self { theme, shown: None }
    }

    /// Puts it at the foot of the notes sidebar as `place` says, laying out its words, wrapped to the sidebar's
    /// width, when they or the width changed.
    pub fn place(&mut self, place: SyncStatusPlace, fonts: &mut Fonts) {
        let Some(status) = place.status else {
            self.shown = None;
            return;
        };
        let content = place.content;
        let (left, room, bottom) = place.strip_foot.map_or_else(
            || {
                (
                    content.origin.x + SYNC_STATUS_LEFT_ROOM,
                    SYNC_STATUS_LEFT_ROOM.mul_add(-2.0, content.size.width),
                    content.origin.y + content.size.height,
                )
            },
            |foot| (foot.origin.x, foot.size.width, foot.origin.y),
        );
        let text_width = u16::try_from(whole_pixels_at_most(room).max(1)).unwrap_or(1);
        let laid_out = match self.shown.take() {
            Some(shown) if shown.status == status && shown.text_width == text_width => {
                shown.laid_out
            }
            _ => fonts.lay_out_paragraph(
                Paragraph::plain(sync_status_words(status), self.theme.sizes.list_second_line),
                text_width,
            ),
        };
        let height = pixels_from_whole_u32(laid_out.height());
        let rect = Rect::new(
            Point::new(left, bottom - SYNC_STATUS_ROOM_BELOW - height),
            Size::new(laid_out.width().ceil(), height),
        );
        self.shown = Some(Shown {
            rect,
            text_width,
            visible: place.shown,
            status,
            laid_out,
        });
    }

    /// It stops showing, as the sidebar closes.
    pub fn hide(&mut self) {
        self.shown = None;
    }

    /// The room it takes at the foot of the notes sidebar, which the notebook switcher sits above: none while it
    /// shows nothing.
    #[must_use]
    pub fn band(&self) -> f32 {
        self.shown
            .as_ref()
            .map_or(0.0, |shown| shown.rect.size.height + SYNC_STATUS_ROOM_BELOW)
    }

    /// Adds its words to a display list, clipped to what shows of the sidebar.
    pub fn draw(&self, display_list: &mut DisplayList) {
        let Some(shown) = self.shown.as_ref() else {
            return;
        };
        let mut words = DisplayList::new();
        shown.laid_out.draw(
            shown.rect.origin,
            TextColours {
                ink: self.theme.secondary_ink,
                highlight: self.theme.label_highlight,
            },
            &mut words,
        );
        display_list.push(DisplayItem::Clip {
            rect: shown.visible,
            corner_radius: 0.0,
            items: words,
        });
    }

    /// Adds itself inside `parent`, the notes sidebar, as text labelled "Sync Status" whose value is its words.
    pub fn describe(&self, parent: ControlId, descriptions: &mut ControlDescriptions) {
        let Some(shown) = self.shown.as_ref() else {
            return;
        };
        let rect = shown
            .rect
            .overlap(shown.visible)
            .unwrap_or_else(|| Rect::new(shown.rect.origin, Size::new(0.0, 0.0)));
        descriptions.push(ControlDescription {
            id: SYNC_STATUS_LINE,
            parent: Some(parent),
            role: Role::Text,
            label: LABEL.to_owned(),
            value: Some(sync_status_words(shown.status).to_owned()),
            rect,
            states: ControlStates::NONE,
            place_in_set: None,
            problem: None,
        });
    }
}
