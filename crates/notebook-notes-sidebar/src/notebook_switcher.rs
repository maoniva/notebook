use drawing::{DisplayItem, DisplayList, RoundedRectShadow};
use geometry::{Point, Rect, Size, whole_pixels_at_most};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, Key, KeyEvent, KeyState, NamedKey,
};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Menu,
    MenuContent, MenuFrom, MenuItem, MenuOpening, Picture, PictureStep, Role, Theme,
};
use notebook_editor::Action;
use notebook_model::NotebookId;
use notebook_store::NotebookSummary;
use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle, TextColours};

mod title;

pub use title::SIDE_ROOM as TITLE_SIDE_ROOM;
pub use title::{TitlePlace, title_scale};

/// The notebook switcher's id, which its menu's items are parts of.
pub const NOTEBOOK_SWITCHER: ControlId = ControlId::new("notebook switcher", 0);

const MENU: ControlId = ControlId::new("notebook switcher menu", 0);
const HEIGHT: f32 = 28.0;
const SIDE_ROOM: f32 = 12.0;
const ROOM_BELOW: f32 = 10.0;
const INSET: f32 = 12.0;
const GAP: f32 = 6.0;
const CHEVRONS_SIZE: f32 = 12.0;
const NAME: ParagraphStyle = ParagraphStyle {
    font_size: 12,
    line_height: 16,
    weight: 600,
    bold_weight: 700,
};
const COUNT: ParagraphStyle = ParagraphStyle {
    font_size: 12,
    line_height: 16,
    weight: 400,
    bold_weight: 600,
};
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
pub const NOTEBOOK_SWITCHER_BAND: f32 = HEIGHT + ROOM_BELOW * 2.0;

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

/// What a choice in the notebook switcher's menu asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwitcherChoice {
    /// The action that opens another notebook.
    Action(Action),
    /// The dialog that makes a notebook.
    NewNotebook,
    /// The dialog that renames the current notebook.
    RenameNotebook,
    /// The dialog that deletes the current notebook.
    DeleteNotebook,
}

/// Every notebook of the library, by name without regard to case, and the current one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LibraryNotebooks<'a> {
    /// Every notebook, each with its name and how many notes it holds.
    pub all: &'a [NotebookSummary],
    /// The notebook the person is in.
    pub current: Option<NotebookId>,
}

/// What the notebook switcher did with an event.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SwitcherResponse {
    /// The event was the switcher's or its menu's, so nothing under it takes it.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// What its menu's choice asks for.
    pub choice: Option<SwitcherChoice>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SwitcherMenuItem {
    Notebook(NotebookId),
    NewNotebook,
    RenameNotebook,
    DeleteNotebook,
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
    menu: Option<Menu<SwitcherMenuItem>>,
    time: HostTime,
}

impl NotebookSwitcher {
    /// A switcher in `theme`, placed nowhere.
    #[must_use]
    pub const fn new(theme: Theme) -> Self {
        Self {
            theme,
            shown: None,
            menu: None,
            time: HostTime(std::time::Duration::ZERO),
        }
    }

    /// Puts it at the foot of the notes sidebar as `place` says, laying out its words when they changed.
    pub fn place(&mut self, place: SwitcherPlace<'_>, fonts: &mut Fonts) {
        let content = place.content;
        let rect = Rect::new(
            Point::new(
                content.origin.x + SIDE_ROOM,
                content.origin.y + content.size.height - ROOM_BELOW - HEIGHT,
            ),
            Size::new(SIDE_ROOM.mul_add(-2.0, content.size.width).max(0.0), HEIGHT),
        );
        let counted = counted_words(place.counted);
        let words = (place.name.to_owned(), counted);
        let count = fonts.lay_out_paragraph(Paragraph::plain(&words.1, COUNT), u16::MAX);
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
        let name_room =
            GAP.mul_add(-2.0, INSET.mul_add(-2.0, rect.size.width) - count.width()) - CHEVRONS_SIZE;
        let name_width = u16::try_from(whole_pixels_at_most(name_room).max(1)).unwrap_or(1);
        let name = interface_kit::cut_to_width(fonts, &words.0, NAME, name_width);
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

    /// It stops showing and taking input, and closes its menu, as the sidebar closes.
    pub fn hide(&mut self, time: HostTime) {
        self.shown = None;
        if let Some(menu) = self.menu.as_mut() {
            menu.close(time);
        }
    }

    /// Closes its menu at `time`.
    pub fn close_menu(&mut self, time: HostTime) {
        if let Some(menu) = self.menu.as_mut() {
            menu.close(time);
        }
    }

    /// Whether its menu is open.
    #[must_use]
    pub fn menu_is_open(&self) -> bool {
        self.menu.as_ref().is_some_and(Menu::is_open)
    }

    /// Opens its menu of every notebook, with a check mark on the current one, as a press on it or a key does.
    pub fn open_menu(
        &mut self,
        notebooks: LibraryNotebooks<'_>,
        (by_key, time): (bool, HostTime),
        fonts: &mut Fonts,
    ) {
        self.time = self.time.max(time);
        let Some(shown) = self.shown.as_ref() else {
            return;
        };
        let mut items: Vec<MenuItem<SwitcherMenuItem>> = notebooks
            .all
            .iter()
            .map(|notebook| {
                MenuItem::item(SwitcherMenuItem::Notebook(notebook.id), &notebook.name)
                    .checked(Some(notebook.id) == notebooks.current)
            })
            .collect();
        items.push(MenuItem::Section);
        items.push(MenuItem::item(
            SwitcherMenuItem::NewNotebook,
            "New Notebook…",
        ));
        items.push(MenuItem::item(
            SwitcherMenuItem::RenameNotebook,
            "Rename Notebook…",
        ));
        if notebooks.all.len() > 1 {
            items.push(MenuItem::item(
                SwitcherMenuItem::DeleteNotebook,
                "Delete Notebook…",
            ));
        }
        let label = shown.words.0.clone();
        self.menu = Some(Menu::open(
            MenuContent {
                id: MENU,
                label,
                items,
            },
            MenuOpening {
                from: MenuFrom::Control(shown.rect),
                within: shown.within,
                by_key,
                time,
            },
            self.theme,
            fonts,
        ));
    }

    /// Takes an event while its menu is open, which is offered every event first, and turns a choice into the action
    /// that opens that notebook, or the dialog it asks for.
    pub fn menu_takes_event(&mut self, event: &HostEvent) -> Option<SwitcherResponse> {
        self.time = self.time.max(event.time);
        let menu = self.menu.as_mut().filter(|menu| menu.is_open())?;
        let response = menu.handle_event(event);
        let choice = response.chosen.map(|item| match item {
            SwitcherMenuItem::Notebook(notebook) => {
                SwitcherChoice::Action(Action::SwitchNotebook(notebook))
            }
            SwitcherMenuItem::NewNotebook => SwitcherChoice::NewNotebook,
            SwitcherMenuItem::RenameNotebook => SwitcherChoice::RenameNotebook,
            SwitcherMenuItem::DeleteNotebook => SwitcherChoice::DeleteNotebook,
        });
        Some(SwitcherResponse {
            taken: response.taken,
            redraw: response.redraw,
            choice,
        })
    }

    /// Whether a press at `point` is on it, so that it opens its menu.
    #[must_use]
    pub fn is_pressed_by(&self, event: &HostEvent) -> bool {
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return false;
        };
        pointer.phase == host_contract::PointerPhase::Down
            && self.shown.as_ref().is_some_and(|shown| {
                shown.rect.contains(pointer.position) && shown.visible.contains(pointer.position)
            })
    }

    /// Moves its menu on to `time`, and lets go of a menu that has gone.
    pub fn advance(&mut self, time: HostTime) {
        self.time = time;
        if let Some(menu) = self.menu.as_mut() {
            menu.advance(time);
            if menu.is_gone(time) {
                self.menu = None;
            }
        }
    }

    /// What its menu asks of the host, as it was last moved on.
    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if let Some(menu) = self.menu.as_mut() {
            menu.drain_requests(self.time, requests);
        }
    }

    /// Whether `point` lies on its open menu.
    #[must_use]
    pub fn menu_contains(&self, point: Point) -> bool {
        self.menu.as_ref().is_some_and(|menu| menu.contains(point))
    }

    /// Adds the capsule to a display list, clipped to what shows of the sidebar: the toolbar's look, the name, the
    /// note count in the secondary ink and the chevrons.
    pub fn draw(&self, paper: drawing::Colour, display_list: &mut DisplayList) {
        let Some(shown) = self.shown.as_ref() else {
            return;
        };
        let theme = &self.theme;
        let rect = shown.rect;
        let mut items = DisplayList::new();
        if let Some(look) = shown.title {
            self.draw_title((shown, look), paper, &mut items);
            display_list.push(DisplayItem::Clip {
                rect: shown.visible,
                corner_radius: 0.0,
                items,
            });
            return;
        }
        self.draw_capsule(rect, &mut items);
        let top = rect.origin.y + (HEIGHT - f32::from(NAME.line_height)) / 2.0;
        let ink = TextColours {
            ink: theme.ink,
            highlight: theme.label_highlight,
        };
        let secondary = TextColours {
            ink: theme.secondary_ink,
            highlight: theme.label_highlight,
        };
        let name_left = rect.origin.x + INSET;
        shown
            .name
            .draw(Point::new(name_left, top.round()), ink, &mut items);
        let count_left = name_left + shown.name.width() + GAP;
        shown
            .count
            .draw(Point::new(count_left, top.round()), secondary, &mut items);
        let chevrons = Rect::new(
            Point::new(
                rect.origin.x + rect.size.width - INSET - CHEVRONS_SIZE,
                rect.origin.y + (HEIGHT - CHEVRONS_SIZE) / 2.0,
            ),
            Size::new(CHEVRONS_SIZE, CHEVRONS_SIZE),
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
        let radius = HEIGHT / 2.0;
        items.push(DisplayItem::RoundedRectShadow(RoundedRectShadow {
            rect,
            corner_radius: radius,
            drop: f32::from(theme.sizes.row_shadow_drop),
            blur_deviation: f32::from(theme.sizes.row_shadow_blur_deviation),
            colour: theme.row_shadow,
        }));
        let fill = if self.menu_is_open() {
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

    /// Adds its open menu to a display list as it looks at `time`, over everything else.
    pub fn draw_menu(&self, time: HostTime, display_list: &mut DisplayList) {
        if let Some(menu) = self.menu.as_ref() {
            menu.draw(time, display_list);
        }
    }

    /// Adds itself inside `parent`, the notes sidebar, as a menu button labelled with the notebook's name, with the
    /// note count as its value, expanded while its menu is open, and the menu inside it.
    pub fn describe(&self, parent: ControlId, descriptions: &mut ControlDescriptions) {
        let Some(shown) = self.shown.as_ref() else {
            return;
        };
        let rect = shown
            .rect
            .overlap(shown.visible)
            .unwrap_or_else(|| Rect::new(shown.rect.origin, Size::new(0.0, 0.0)));
        descriptions.push(ControlDescription {
            id: NOTEBOOK_SWITCHER,
            parent: Some(parent),
            role: Role::MenuButton,
            label: shown.words.0.clone(),
            value: Some(shown.words.1.clone()),
            rect,
            states: ControlStates::NONE.with_if(ControlState::Expanded, self.menu_is_open()),
            place_in_set: None,
            problem: None,
        });
        if let Some(menu) = self.menu.as_ref() {
            menu.describe(Some(NOTEBOOK_SWITCHER), descriptions);
        }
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

/// Whether `key` opens a menu button's menu while it has the keyboard's focus: Return, Space, Down or Up.
#[must_use]
pub fn opens_menu(key: &KeyEvent) -> bool {
    key.state == KeyState::Pressed
        && match &key.key {
            Key::Named(NamedKey::Enter | NamedKey::ArrowDown | NamedKey::ArrowUp) => true,
            Key::Character(text) => text == " " && !key.repeat,
            Key::Named(_) => false,
        }
}
