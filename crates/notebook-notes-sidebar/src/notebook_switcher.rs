use crate::sidebar_menus::{NotesSidebarMenu, NotesSidebarMenuItem, NotesSidebarMenuOpener};
use crate::theme::{
    SWITCHER_CHEVRONS_SIZE, SWITCHER_GAP, SWITCHER_INSET, SWITCHER_NAME_BOLD_WEIGHT,
    SWITCHER_NAME_WEIGHT,
};
use drawing::{DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Size, whole_pixels_at_most};
use interface_kit::{
    ControlId, ControlState, ControlStates, MenuContent, MenuFrom, MenuItem, MenuOpenedBy,
    MenuShown, Picture, PictureStep, Theme, draw_glass,
};
use notebook_editor::SearchMode;
use notebook_model::{NotebookId, NotebookSummary};
use text_layout::{Fonts, ParagraphLayout, ParagraphStyle, TextColours};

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

/// Where the notebook switcher lies and what it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitcherPlace<'a> {
    /// Where it lies now.
    pub rect: Rect,
    /// How wide it is while the search button has not grown, which its words are cut to.
    pub width_at_rest: f32,
    /// Whether search mode is on, in which it gives way to the search field and takes no press.
    pub search_mode: SearchMode,
    /// The current notebook's name.
    pub name: &'a str,
    /// How many notes the note list shows.
    pub counted: CountedNotes,
}

/// How many notes the note list shows, which the notebook switcher reads under the notebook's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountedNotes {
    /// The notebook's notes, as "1 note" or "3 notes".
    Notes(usize),
    /// Its notes in Recently Deleted, as "1 deleted note" or "3 deleted notes".
    Deleted(usize),
}

/// Every notebook of the library, by name without regard to case, and the current one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LibraryNotebooks<'a> {
    /// Every notebook, each with its name and how many notes it holds.
    pub all: &'a [NotebookSummary],
    /// The notebook the person is in.
    pub current: Option<NotebookId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SwitcherWords {
    name: String,
    count: CountWords,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct CountWords {
    whole: String,
    short: String,
}

#[derive(Clone, Debug, PartialEq)]
struct Shown {
    rect: Rect,
    width_at_rest: f32,
    search_mode: SearchMode,
    words: SwitcherWords,
    name: ParagraphLayout,
    count: ParagraphLayout,
}

/// The capsule over the foot of the notes sidebar that shows the current notebook's name over how many notes it holds.
///
/// Its words are cut to its width, so it keeps one size whatever they say. A count of deleted notes too wide for it is
/// drawn as "12 deleted" first.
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

    /// Puts it over the foot of the notes sidebar as `place` says, laying out its words when they or the room for them
    /// changed.
    pub fn place(&mut self, place: SwitcherPlace<'_>, fonts: &mut Fonts) {
        let words = SwitcherWords {
            name: place.name.to_owned(),
            count: CountWords::of(place.counted),
        };
        let laid_out = self.shown.take().filter(|shown| {
            shown.words == words && shown.width_at_rest.total_cmp(&place.width_at_rest).is_eq()
        });
        let (name, count) = laid_out.map_or_else(
            || self.lay_out(&words.name, &words.count, place.width_at_rest, fonts),
            |shown| (shown.name, shown.count),
        );
        self.shown = Some(Shown {
            rect: place.rect,
            width_at_rest: place.width_at_rest,
            search_mode: place.search_mode,
            words,
            name,
            count,
        });
    }

    fn lay_out(
        &self,
        name: &str,
        count: &CountWords,
        width: f32,
        fonts: &mut Fonts,
    ) -> (ParagraphLayout, ParagraphLayout) {
        let room = SWITCHER_INSET.mul_add(-2.0, width) - SWITCHER_GAP - SWITCHER_CHEVRONS_SIZE;
        let room = u16::try_from(whole_pixels_at_most(room).max(1)).unwrap_or(1);
        let count_style = self.theme.sizes.list_second_line;
        let whole_width = interface_kit::width_of(fonts, &count.whole, count_style);
        let count = if whole_width > f32::from(room) {
            &count.short
        } else {
            &count.whole
        };
        (
            interface_kit::cut_to_width(fonts, name, name_style(&self.theme), room),
            interface_kit::cut_to_width(fonts, count, count_style, room),
        )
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
                    label: shown.words.name.clone(),
                    items,
                },
                from: MenuFrom::Control(shown.rect),
                opened_by: MenuOpenedBy::key_or_press(by_key),
            },
        })
    }

    /// Whether it is placed and can be pressed.
    #[must_use]
    pub fn can_be_pressed(&self) -> bool {
        self.shown.as_ref().is_some_and(Shown::can_be_pressed)
    }

    /// How it shows, its menu open or not, for the notes sidebar's views.
    #[must_use]
    pub fn look(&self, menu_open: bool) -> SwitcherLook {
        SwitcherLook {
            shown: self.shown.clone(),
            theme: self.theme,
            menu_open,
        }
    }
}

/// How the notebook switcher shows, as its place laid it out: for a view to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitcherLook {
    shown: Option<Shown>,
    theme: Theme,
    menu_open: bool,
}

impl SwitcherLook {
    /// Where it lies, while it is placed.
    #[must_use]
    pub fn rect(&self) -> Option<Rect> {
        Some(self.shown.as_ref()?.rect)
    }

    /// Whether it is placed and can be pressed.
    #[must_use]
    pub fn can_be_pressed(&self) -> bool {
        self.shown.as_ref().is_some_and(Shown::can_be_pressed)
    }

    /// The notebook's name, its label.
    #[must_use]
    pub fn name(&self) -> String {
        self.shown
            .as_ref()
            .map(|shown| shown.words.name.clone())
            .unwrap_or_default()
    }

    /// How many notes the notebook holds, in words, its value.
    #[must_use]
    pub fn counted(&self) -> String {
        self.shown
            .as_ref()
            .map(|shown| shown.words.count.whole.clone())
            .unwrap_or_default()
    }

    /// The states it is described in: expanded while its menu is open.
    #[must_use]
    pub const fn states(&self) -> ControlStates {
        ControlStates::NONE.with_if(ControlState::Expanded, self.menu_open)
    }

    /// Adds the capsule to a display list: the controls' shadow, fill and
    /// hairline, the name over the note count in the secondary ink, and the chevrons. As the search field grows over
    /// its room its words are cut off and it fades, and it is gone once no more than a circle is left of it.
    pub fn draw(&self, display_list: &mut DisplayList) {
        let Some(shown) = self.shown.as_ref() else {
            return;
        };
        let Size { width, height } = shown.rect.size;
        let room_at_rest = shown.width_at_rest - height;
        let room_now = width - height;
        if room_at_rest <= 0.0 || room_now <= 0.0 {
            return;
        }
        let left_over = room_now / room_at_rest;
        let mut items = DisplayList::new();
        self.draw_capsule(shown, &mut items);
        let opacity = geometry::opacity_nearest(f64::from(left_over) * 255.0);
        if opacity == u8::MAX {
            display_list.push_all_of(&items);
        } else {
            display_list.push(DisplayItem::Group(Group::new(items).faded(opacity)));
        }
    }

    fn draw_capsule(&self, shown: &Shown, items: &mut DisplayList) {
        let theme = &self.theme;
        let rect = shown.rect;
        draw_glass(theme, rect, items);
        if self.menu_open {
            items.push(DisplayItem::FillRoundedRect {
                rect,
                corner_radius: rect.size.height / 2.0,
                colour: theme.on_fill,
            });
        }
        let mut words = DisplayList::new();
        self.draw_words(shown, rect, &mut words);
        items.push(DisplayItem::Clip {
            rect,
            corner_radius: rect.size.height / 2.0,
            items: words,
        });
    }

    /// Adds the capsule as it looks while a press holds it, over how [`Self::draw`] shows it, from the display list's
    /// own corner: the held fill and the words. While its menu is open it keeps the look of that.
    pub fn draw_held(&self, display_list: &mut DisplayList) {
        let Some(shown) = self.shown.as_ref().filter(|_| !self.menu_open) else {
            return;
        };
        let rect = Rect::new(Point::new(0.0, 0.0), shown.rect.size);
        display_list.push(DisplayItem::FillRoundedRect {
            rect,
            corner_radius: rect.size.height / 2.0,
            colour: self.theme.held_fill,
        });
        self.draw_words(shown, rect, display_list);
    }

    fn draw_words(&self, shown: &Shown, rect: Rect, items: &mut DisplayList) {
        let theme = &self.theme;
        let ink = |ink| TextColours {
            ink,
            highlight: theme.label_highlight,
        };
        let name_height = f32::from(name_style(theme).line_height);
        let count_height = f32::from(theme.sizes.list_second_line.line_height);
        let left = rect.origin.x + SWITCHER_INSET;
        let top = rect.origin.y + ((rect.size.height - name_height - count_height) / 2.0).round();
        shown
            .name
            .draw(Point::new(left, top), ink(theme.ink), items);
        shown.count.draw(
            Point::new(left, top + name_height),
            ink(theme.secondary_ink),
            items,
        );
        let chevrons = Rect::new(
            Point::new(
                rect.origin.x + rect.size.width - SWITCHER_INSET - SWITCHER_CHEVRONS_SIZE,
                rect.origin.y + (rect.size.height - SWITCHER_CHEVRONS_SIZE) / 2.0,
            ),
            Size::new(SWITCHER_CHEVRONS_SIZE, SWITCHER_CHEVRONS_SIZE),
        );
        CHEVRONS.draw(chevrons, theme.secondary_ink, items);
    }
}

impl Shown {
    fn can_be_pressed(&self) -> bool {
        self.search_mode == SearchMode::Off
    }
}

const fn name_style(theme: &Theme) -> ParagraphStyle {
    ParagraphStyle {
        weight: SWITCHER_NAME_WEIGHT,
        bold_weight: SWITCHER_NAME_BOLD_WEIGHT,
        ..theme.sizes.list_first_line
    }
}

impl CountWords {
    fn of(counted: CountedNotes) -> Self {
        let (count, of_what) = match counted {
            CountedNotes::Notes(1) => return Self::always("1 note".to_owned()),
            CountedNotes::Notes(count) => return Self::always(format!("{count} notes")),
            CountedNotes::Deleted(1) => (1, "note"),
            CountedNotes::Deleted(count) => (count, "notes"),
        };
        Self {
            whole: format!("{count} deleted {of_what}"),
            short: format!("{count} deleted"),
        }
    }

    fn always(words: String) -> Self {
        Self {
            short: words.clone(),
            whole: words,
        }
    }
}
