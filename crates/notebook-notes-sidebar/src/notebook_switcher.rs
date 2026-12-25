use crate::sidebar_menus::{NotesSidebarMenu, NotesSidebarMenuItem, NotesSidebarMenuOpener};
use crate::theme::{
    SWITCHER_CHEVRONS_SIZE, SWITCHER_COUNT, SWITCHER_GAP, SWITCHER_HEIGHT, SWITCHER_INSET,
    SWITCHER_NAME, SWITCHER_ROOM_BELOW, SWITCHER_SIDE_ROOM,
};
use drawing::{DisplayItem, DisplayList, RoundedRectShadow};
use geometry::{Point, Rect, Size, whole_pixels_at_most};
use interface_kit::{
    ControlId, ControlState, ControlStates, MenuContent, MenuFrom, MenuItem, MenuOpenedBy,
    MenuShown, Picture, PictureStep, Theme,
};
use notebook_model::{NotebookId, NotebookSummary};
use text_layout::{Fonts, Paragraph, ParagraphLayout, TextColours};

mod title;

pub use title::{TitlePlace, title_scale};

/// The notebook switcher's id, which its menu's items are parts of.
pub const NOTEBOOK_SWITCHER: ControlId = ControlId::new("notebook switcher", 0);

const MENU: ControlId = ControlId::new("notebook switcher menu", 0);
const CHEVRONS: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(7.0, 9.5),
        PictureStep::LineTo(12.0, 4.5),
        PictureStep::LineTo(17.0, 9.5),
        PictureStep::MoveTo(7.0, 14.5),
        PictureStep::LineTo(12.0, 19.5),
        PictureStep::LineTo(17.0, 14.5),
    ],
};

/// The room the notebook switcher keeps at the foot of the notes sidebar, below the note list.
pub const NOTEBOOK_SWITCHER_BAND: f32 = SWITCHER_HEIGHT + SWITCHER_ROOM_BELOW * 2.0;

/// Where the notebook switcher lies and what it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitcherPlace<'a> {
    /// Where the notes sidebar's content is laid out, at its whole width.
    pub content: Rect,
    /// The part of the app area the sidebar covers now.
    pub shown: Rect,
    /// The room a menu stays inside: the app area.
    pub within: Rect,
    /// The current notebook's name.
    pub name: &'a str,
    /// How many notes the note list shows.
    pub counted: CountedNotes,
}

/// How many notes the note list shows, which the notebook switcher reads beside the notebook's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountedNotes {
    /// The notebook's notes, as "1 note" or "3 notes".
    Notes(usize),
    /// Its notes in Recently Deleted, as "1 deleted note" or "3 deleted notes".
    Deleted(usize),
    /// The search hits among its notes, as "1 result", "3 results" or "No Matches".
    SearchHits(usize),
}

/// Every notebook of the library, by name without regard to case, and the current one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LibraryNotebooks<'a> {
    /// Every notebook, each with its name and how many notes it holds.
    pub all: &'a [NotebookSummary],
    /// The notebook the person is in.
    pub current: Option<NotebookId>,
}

#[derive(Clone, Debug, PartialEq)]
struct Shown {
    rect: Rect,
    visible: Rect,
    within: Rect,
    words: (String, String),
    name: ParagraphLayout,
    count: ParagraphLayout,
    title: Option<title::TitleLook>,
}

/// The capsule at the foot of the notes sidebar that shows the current notebook's name and how many notes it holds.
///
/// It opens a menu of every notebook by name, with a check mark on the current one, then the items that make, rename
/// and delete a notebook. Delete Notebook… is there only while there is more than one notebook.
#[derive(Clone, Debug, PartialEq)]
pub struct NotebookSwitcher {
    theme: Theme,
    shown: Option<Shown>,
}

impl NotebookSwitcher {
    /// A switcher in `theme`, placed nowhere.
    #[must_use]
    pub const fn new(theme: Theme) -> Self {
        Self { theme, shown: None }
    }

    /// Draws it in `theme` from now on, laid out as before: a theme of another appearance, with the same sizes.
    pub const fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Puts it at the foot of the notes sidebar as `place` says, laying out its words when they changed.
    pub fn place(&mut self, place: SwitcherPlace<'_>, fonts: &mut Fonts) {
        let content = place.content;
        let rect = Rect::new(
            Point::new(
                content.origin.x + SWITCHER_SIDE_ROOM,
                content.origin.y + content.size.height - SWITCHER_ROOM_BELOW - SWITCHER_HEIGHT,
            ),
            Size::new(
                SWITCHER_SIDE_ROOM
                    .mul_add(-2.0, content.size.width)
                    .max(0.0),
                SWITCHER_HEIGHT,
            ),
        );
        let counted = counted_words(place.counted);
        let words = (place.name.to_owned(), counted);
        let same = self.shown.as_ref().is_some_and(|shown| {
            shown.words == words && shown.rect.size == rect.size && shown.title.is_none()
        });
        if same {
            if let Some(shown) = self.shown.as_mut() {
                shown.rect = rect;
                shown.visible = place.shown;
                shown.within = place.within;
            }
            return;
        }
        let count = fonts.lay_out_paragraph(Paragraph::plain(&words.1, SWITCHER_COUNT), u16::MAX);
        let name_room = SWITCHER_GAP.mul_add(
            -2.0,
            SWITCHER_INSET.mul_add(-2.0, rect.size.width) - count.width(),
        ) - SWITCHER_CHEVRONS_SIZE;
        let name_width = u16::try_from(whole_pixels_at_most(name_room).max(1)).unwrap_or(1);
        let name = interface_kit::cut_to_width(fonts, &words.0, SWITCHER_NAME, name_width);
        self.shown = Some(Shown {
            rect,
            visible: place.shown,
            within: place.within,
            words,
            name,
            count,
            title: None,
        });
    }

    /// It stops showing and taking input, as the sidebar closes, which drops its menu with its view.
    pub fn hide(&mut self) {
        self.shown = None;
    }

    /// Its menu of every notebook, with a check mark on the current one, as a press on it or a key opens it, or
    /// nothing while it is not placed.
    #[must_use]
    pub fn menu(&self, notebooks: LibraryNotebooks<'_>, by_key: bool) -> Option<NotesSidebarMenu> {
        let shown = self.shown.as_ref()?;
        let mut items: Vec<MenuItem<NotesSidebarMenuItem>> = notebooks
            .all
            .iter()
            .map(|notebook| {
                MenuItem::item(NotesSidebarMenuItem::Notebook(notebook.id), &notebook.name)
                    .checked(Some(notebook.id) == notebooks.current)
            })
            .collect();
        items.push(MenuItem::Section);
        items.push(MenuItem::item(
            NotesSidebarMenuItem::NewNotebook,
            "New Notebook…",
        ));
        items.push(MenuItem::item(
            NotesSidebarMenuItem::RenameNotebook,
            "Rename Notebook…",
        ));
        if notebooks.all.len() > 1 {
            items.push(MenuItem::item(
                NotesSidebarMenuItem::DeleteNotebook,
                "Delete Notebook…",
            ));
        }
        Some(NotesSidebarMenu {
            opener: NotesSidebarMenuOpener::NotebookSwitcher,
            shown: MenuShown {
                content: MenuContent {
                    id: MENU,
                    label: shown.words.0.clone(),
                    items,
                },
                from: MenuFrom::Control(shown.rect),
                opened_by: MenuOpenedBy::key_or_press(by_key),
            },
        })
    }

    /// Whether it is placed.
    #[must_use]
    pub const fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    /// How it shows, drawn on `paper`, its menu open or not, for the notes sidebar's views.
    #[must_use]
    pub fn look(&self, paper: drawing::Colour, menu_open: bool) -> SwitcherLook {
        SwitcherLook {
            shown: self.shown.clone(),
            theme: self.theme,
            menu_open,
            paper,
        }
    }
}

/// How the notebook switcher shows, as its place laid it out: for a view to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitcherLook {
    shown: Option<Shown>,
    theme: Theme,
    menu_open: bool,
    paper: drawing::Colour,
}

impl SwitcherLook {
    /// The part of the app area a press on it opens its menu from: where it lies, inside what shows of the sidebar.
    #[must_use]
    pub fn pressed_at(&self) -> Option<Rect> {
        let shown = self.shown.as_ref()?;
        shown.rect.overlap(shown.visible)
    }

    /// Where it is described: what shows of it, or nothing at its corner while none of it shows.
    #[must_use]
    pub fn described_at(&self) -> Option<Rect> {
        let shown = self.shown.as_ref()?;
        Some(
            shown
                .rect
                .overlap(shown.visible)
                .unwrap_or_else(|| Rect::new(shown.rect.origin, Size::new(0.0, 0.0))),
        )
    }

    /// Whether it is placed.
    #[must_use]
    pub const fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    /// The notebook's name, its label.
    #[must_use]
    pub fn name(&self) -> String {
        self.shown
            .as_ref()
            .map(|shown| shown.words.0.clone())
            .unwrap_or_default()
    }

    /// How many notes the notebook holds, in words, its value.
    #[must_use]
    pub fn counted(&self) -> String {
        self.shown
            .as_ref()
            .map(|shown| shown.words.1.clone())
            .unwrap_or_default()
    }

    /// The states it is described in: expanded while its menu is open.
    #[must_use]
    pub const fn states(&self) -> ControlStates {
        ControlStates::NONE.with_if(ControlState::Expanded, self.menu_open)
    }

    /// Adds the capsule to a display list, clipped to what shows of the sidebar: the toolbar's look, the name, the
    /// note count in the secondary ink and the chevrons.
    pub fn draw(&self, display_list: &mut DisplayList) {
        let Some(shown) = self.shown.as_ref() else {
            return;
        };
        let theme = &self.theme;
        let rect = shown.rect;
        let mut items = DisplayList::new();
        if let Some(look) = shown.title {
            self.draw_title(shown, look, &mut items);
            display_list.push(DisplayItem::Clip {
                rect: shown.visible,
                corner_radius: 0.0,
                items,
            });
            return;
        }
        self.draw_capsule(rect, &mut items);
        let top = rect.origin.y + (SWITCHER_HEIGHT - f32::from(SWITCHER_NAME.line_height)) / 2.0;
        let ink = TextColours {
            ink: theme.ink,
            highlight: theme.label_highlight,
        };
        let secondary = TextColours {
            ink: theme.secondary_ink,
            highlight: theme.label_highlight,
        };
        let name_left = rect.origin.x + SWITCHER_INSET;
        shown
            .name
            .draw(Point::new(name_left, top.round()), ink, &mut items);
        let count_left = name_left + shown.name.width() + SWITCHER_GAP;
        shown
            .count
            .draw(Point::new(count_left, top.round()), secondary, &mut items);
        let chevrons = Rect::new(
            Point::new(
                rect.origin.x + rect.size.width - SWITCHER_INSET - SWITCHER_CHEVRONS_SIZE,
                rect.origin.y + (SWITCHER_HEIGHT - SWITCHER_CHEVRONS_SIZE) / 2.0,
            ),
            Size::new(SWITCHER_CHEVRONS_SIZE, SWITCHER_CHEVRONS_SIZE),
        );
        CHEVRONS.draw(chevrons, theme.secondary_ink, &mut items);
        display_list.push(DisplayItem::Clip {
            rect: shown.visible,
            corner_radius: 0.0,
            items,
        });
    }

    fn draw_capsule(&self, rect: Rect, items: &mut DisplayList) {
        let theme = &self.theme;
        let radius = SWITCHER_HEIGHT / 2.0;
        items.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
            rect,
            corner_radius: radius,
            drop: f32::from(theme.sizes.row_shadow_drop),
            blur_deviation: f32::from(theme.sizes.row_shadow_blur_deviation),
            colour: theme.row_shadow,
        }));
        let fill = if self.menu_open {
            theme.on_fill
        } else {
            theme.row_fill
        };
        items.push(DisplayItem::FillRoundedRect {
            rect,
            corner_radius: radius,
            colour: fill,
        });
        let edge = f32::from(theme.sizes.row_edge_width);
        let inset = Rect::new(
            Point::new(rect.origin.x + edge / 2.0, rect.origin.y + edge / 2.0),
            Size::new(rect.size.width - edge, rect.size.height - edge),
        );
        items.push(DisplayItem::StrokePath {
            path: interface_kit::rounded_path(inset, radius - edge / 2.0),
            width: edge,
            colour: theme.row_edge,
        });
    }
}

fn counted_words(counted: CountedNotes) -> String {
    match counted {
        CountedNotes::Notes(1) => "1 note".to_owned(),
        CountedNotes::Notes(count) => format!("{count} notes"),
        CountedNotes::Deleted(1) => "1 deleted note".to_owned(),
        CountedNotes::Deleted(count) => format!("{count} deleted notes"),
        CountedNotes::SearchHits(0) => "No Matches".to_owned(),
        CountedNotes::SearchHits(1) => "1 result".to_owned(),
        CountedNotes::SearchHits(count) => format!("{count} results"),
    }
}
