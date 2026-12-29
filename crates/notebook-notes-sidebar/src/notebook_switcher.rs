use crate::controls::NotesSidebarControls;
use crate::sidebar_menus::{NotesSidebarMenu, NotesSidebarMenuItem, NotesSidebarMenuOpener};
use crate::theme::{
    SWITCHER_CHEVRONS_SIZE, SWITCHER_GAP, SWITCHER_INSET, SWITCHER_NAME_BOLD_WEIGHT,
    SWITCHER_NAME_WEIGHT,
};
use drawing::{DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Size, whole_pixels_at_most};
use host_contract::MenuPicture;
use interface_kit::{
    ControlId, ControlState, ControlStates, MenuButton, MenuContent, MenuFrom, MenuItem,
    MenuOpenedBy, MenuShown, Picture, PictureStep, Theme, draw_floating_glass,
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
}

impl<'a> SwitcherPlace<'a> {
    /// Where the switcher lies among `controls`, showing `name`.
    #[must_use]
    pub fn among(controls: &NotesSidebarControls, name: &'a str) -> Self {
        Self {
            rect: controls.notebook_switcher(),
            width_at_rest: controls.notebook_switcher_at_rest().size.width,
            search_mode: controls.search_mode,
            name,
        }
    }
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
    width_at_rest: f32,
    search_mode: SearchMode,
    name: String,
    name_layout: ParagraphLayout,
}

/// The capsule over the foot of the notes sidebar that shows the current notebook's name.
///
/// The name is cut to its width, so it keeps one size whatever the notebook is called.
///
/// It opens a menu of every notebook by name over how many notes it holds, with a check mark on the current one, then
/// the items that make, rename and delete a notebook, which are a row of buttons where the host's menus have such rows.
/// With one notebook Delete is greyed in the row, and left out of a list.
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

    /// Puts it over the foot of the notes sidebar as `place` says, laying out the name when it or the room for it
    /// changed.
    pub fn place(&mut self, place: SwitcherPlace<'_>, fonts: &mut Fonts) {
        let laid_out = self.shown.take().filter(|shown| {
            shown.name == place.name && shown.width_at_rest.total_cmp(&place.width_at_rest).is_eq()
        });
        let name_layout = laid_out.map_or_else(
            || self.lay_out(place.name, place.width_at_rest, fonts),
            |shown| shown.name_layout,
        );
        self.shown = Some(Shown {
            rect: place.rect,
            width_at_rest: place.width_at_rest,
            search_mode: place.search_mode,
            name: place.name.to_owned(),
            name_layout,
        });
    }

    fn lay_out(&self, name: &str, width: f32, fonts: &mut Fonts) -> ParagraphLayout {
        let room = SWITCHER_INSET.mul_add(-2.0, width) - SWITCHER_GAP - SWITCHER_CHEVRONS_SIZE;
        let room = u16::try_from(whole_pixels_at_most(room).max(1)).unwrap_or(1);
        interface_kit::cut_to_width(fonts, name, name_style(&self.theme), room)
    }

    /// It stops showing and taking input, as the sidebar closes, which drops its menu with its view.
    pub fn hide(&mut self) {
        self.shown = None;
    }

    /// Its menu of every notebook, each over its count of notes, with a check mark on the current one, as a press
    /// on it or a key opens it, or nothing while it is not placed.
    #[must_use]
    pub fn menu(&self, notebooks: LibraryNotebooks<'_>, by_key: bool) -> Option<NotesSidebarMenu> {
        let shown = self.shown.as_ref()?;
        let mut items: Vec<MenuItem<NotesSidebarMenuItem>> = notebooks
            .all
            .iter()
            .map(|notebook| {
                MenuItem::item(NotesSidebarMenuItem::Notebook(notebook.id), &notebook.name)
                    .with_second_line(&note_count_words(notebook.note_count))
                    .checked(Some(notebook.id) == notebooks.current)
            })
            .collect();
        items.push(MenuItem::Section);
        items.extend(notebook_changes(notebooks.all.len() > 1));
        Some(NotesSidebarMenu {
            opener: NotesSidebarMenuOpener::NotebookSwitcher,
            shown: MenuShown {
                content: MenuContent {
                    id: MENU,
                    label: shown.name.clone(),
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
            .map(|shown| shown.name.clone())
            .unwrap_or_default()
    }

    /// The states it is described in: expanded while its menu is open.
    #[must_use]
    pub const fn states(&self) -> ControlStates {
        ControlStates::NONE.with_if(ControlState::Expanded, self.menu_open)
    }

    /// Adds the capsule to a display list: the controls' shadow, fill and hairline, the name, and the chevrons.
    /// As the search field grows over its room the name is cut off and it fades, and it is gone once no more than a
    /// circle is left of it.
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
        draw_floating_glass(theme, rect, items);
        if self.menu_open {
            items.push(DisplayItem::FillRoundedRect {
                rect,
                corner_radius: rect.size.height / 2.0,
                colour: theme.on_fill,
            });
        }
        let mut inside = DisplayList::new();
        self.draw_name_and_chevrons(shown, rect, &mut inside);
        items.push(DisplayItem::Clip {
            rect,
            corner_radius: rect.size.height / 2.0,
            items: inside,
        });
    }

    /// Adds the capsule as it looks while a press holds it, over how [`Self::draw`] shows it, from the display list's
    /// own corner: the held fill, the name and the chevrons. While its menu is open it keeps the look of that.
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
        self.draw_name_and_chevrons(shown, rect, display_list);
    }

    fn draw_name_and_chevrons(&self, shown: &Shown, rect: Rect, items: &mut DisplayList) {
        let theme = &self.theme;
        let name_height = f32::from(name_style(theme).line_height);
        let left = rect.origin.x + SWITCHER_INSET;
        let top = rect.origin.y + ((rect.size.height - name_height) / 2.0).round();
        shown.name_layout.draw(
            Point::new(left, top),
            TextColours {
                ink: theme.ink,
                highlight: theme.label_highlight,
            },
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

fn notebook_changes(can_delete: bool) -> [MenuItem<NotesSidebarMenuItem>; 3] {
    let delete = MenuButton::new("Delete").destructive_in_a_row();
    [
        MenuItem::item(NotesSidebarMenuItem::NewNotebook, "New Notebook…")
            .with_picture(MenuPicture::Plus)
            .as_button(MenuButton::new("New")),
        MenuItem::item(NotesSidebarMenuItem::RenameNotebook, "Rename Notebook…")
            .with_picture(MenuPicture::Pencil)
            .as_button(MenuButton::new("Rename")),
        MenuItem::item(NotesSidebarMenuItem::DeleteNotebook, "Delete Notebook…")
            .with_picture(MenuPicture::TrashCan)
            .as_button(if can_delete {
                delete
            } else {
                delete.left_out_of_a_list()
            })
            .enabled(can_delete),
    ]
}

fn note_count_words(count: u64) -> String {
    match count {
        0 => "No notes".to_owned(),
        1 => "1 note".to_owned(),
        count => format!("{count} notes"),
    }
}
