use drawing::{Colour, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::HitKind;
use interface_kit::{
    ControlState, ControlStates, DialogAnswer, DrawContext, Length, ListRooms, ListRow,
    ListRowLook, Placing, Role, RowGlide, RowReveal, Style, Theme, View, column,
    draw_list_row_action, list_row_action_places, shown_when,
};
use notebook_model::NoteId;
use reactive_values::{Derived, Reactive, Readable, Worker, derived};
use text_layout::TextColours;

use super::NoteRow;
use super::row_lists::row_lists;
use crate::note_list_rows::NotesFound;
use crate::row_menu::{NoteRowMenu, NoteRowMenuProps, note_row_menu};
use crate::sidebar_dialogs::{
    NotesSidebarDialog, NotesSidebarDialogOpener, NotesSidebarDialogProps, notes_sidebar_dialog,
};
use crate::sidebar_menus::NotesSidebarMenu;
use crate::sidebar_menus::NotesSidebarMenuItem;
use crate::sidebar_views::NOTES_SIDEBAR;
use crate::sidebar_words::SidebarWords;

/// How the note list shows, as its views draw it: where it lies inside the part of the sidebar that shows, what it says
/// in place of rows, and what is drawn over it.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteListLook {
    pub(super) shown: Rect,
    pub(super) region: Option<Rect>,
    pub(super) rooms: ListRooms,
    pub(super) theme: Theme,
    pub(super) paper: Colour,
    pub(super) swipes: bool,
    pub(super) searched: bool,
    pub(super) found_gone: Vec<NoteId>,
    pub(super) empty_words: Vec<(SidebarWords, Rect)>,
    pub(super) over_list: DisplayList,
    pub(crate) row_menu: Option<NoteRowMenu>,
    pub(crate) menu: Option<NotesSidebarMenu>,
    pub(crate) dialog: Option<NotesSidebarDialog>,
}

impl NoteListLook {
    pub(super) const fn hidden(theme: &Theme, over_list: DisplayList) -> Self {
        Self {
            shown: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            region: None,
            rooms: ListRooms {
                above: 0.0,
                below: 0.0,
            },
            theme: *theme,
            paper: Colour::opaque(255, 255, 255),
            swipes: false,
            searched: false,
            found_gone: Vec::new(),
            empty_words: Vec::new(),
            over_list,
            row_menu: None,
            menu: None,
            dialog: None,
        }
    }

    /// The note list with `row_menu` open on one of its rows.
    #[must_use]
    pub fn with_row_menu(self, row_menu: Option<NoteRowMenu>) -> Self {
        Self { row_menu, ..self }
    }

    /// The note list with `menu` open on the notebook switcher or the note order button.
    #[must_use]
    pub fn with_menu(self, menu: Option<NotesSidebarMenu>) -> Self {
        Self { menu, ..self }
    }

    /// The note list with `dialog` open on one of the notes sidebar's controls or rows.
    #[must_use]
    pub fn with_dialog(self, dialog: Option<NotesSidebarDialog>) -> Self {
        Self { dialog, ..self }
    }

    /// A note list that shows nothing, before the app has started.
    #[must_use]
    pub const fn not_started() -> Self {
        Self::hidden(&Theme::LIGHT, DisplayList::new())
    }

    pub(super) fn is_finger_sized(&self) -> bool {
        self.theme.sizes == interface_kit::ControlSizes::FINGER
    }
}

/// What the note list's views are given: how it shows, its rows, the marked and revealed rows, the value its scrolled
/// place is kept in, and the actions its presses send.
#[derive(Debug)]
pub struct NoteListProps<A> {
    /// How it shows.
    pub look: Reactive<NoteListLook>,
    /// Its rows while it is not searched.
    pub rows: Reactive<Vec<NoteRow>>,
    /// The search, holding the rows it shows while it is searched.
    pub found: Worker<NotesFound>,
    /// The key of the marked row.
    pub marked: Reactive<Option<u64>>,
    /// The row it reveals.
    pub revealed: Reactive<Option<RowReveal>>,
    /// The row it glides into its place.
    pub glided: Reactive<Option<RowGlide>>,
    /// Where how far it has scrolled is kept.
    pub offset: Reactive<f64>,
    /// The action of a press on a row.
    pub row_pressed: fn(u64) -> A,
    /// The action of a secondary press on a row, at a point of the app area.
    pub row_menu_wanted: fn(u64, Point) -> A,
    /// The action of an item chosen in a menu of the notes sidebar: a row's, the notebook switcher's or the note
    /// order menu.
    pub menu_chosen: fn(NotesSidebarMenuItem) -> A,
    /// The action of a menu of the notes sidebar closing.
    pub menu_closed: fn() -> A,
    /// The action of a button pressed in a dialog of the notes sidebar.
    pub dialog_answered: fn(DialogAnswer) -> A,
    /// The action of a finger's swipe of a row.
    pub row_swiped: fn(u64) -> A,
    /// The action of a press on one of a row's actions, by its place among them.
    pub row_action: fn(u64, usize) -> A,
}

impl<A> Clone for NoteListProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for NoteListProps<A> {}

/// The note list as views: its rows in the kit's list, sized for a finger or a mouse, and what an empty list says,
/// cut to the part of the sidebar that shows, under what is drawn over it.
#[must_use]
pub fn note_list<A: Clone + 'static>(props: NoteListProps<A>) -> View<A> {
    let look = props.look;
    column((
        column((
            column(row_lists(props)).style(whole_area()),
            shown_when(
                look.map(|look| !look.empty_words.is_empty()),
                "note list empty words shown",
                look,
                first_empty_words,
            )
            .style(whole_area()),
            shown_when(
                look.map(|look| look.empty_words.len() > 1),
                "note list empty hint shown",
                look,
                second_empty_words,
            )
            .style(whole_area()),
        ))
        .named("note list shown")
        .style_from(look, |look| placed_at(look.shown))
        .clips(),
        column(())
            .named("note list over")
            .style(whole_area())
            .draw_from(look, |look, _, display_list| {
                for item in look.over_list.items() {
                    display_list.push(item.clone());
                }
            }),
    ))
    .named("note list views")
    .style(whole_area())
}

#[derive(Clone, Debug, PartialEq)]
struct RowShown {
    row: NoteRow,
    marked: bool,
    theme: Theme,
    paper: Colour,
}

pub(super) fn note_row<A: Clone + 'static>(
    key: u64,
    data: Reactive<NoteRow>,
    props: NoteListProps<A>,
) -> View<A> {
    let (look, marked) = (props.look, props.marked);
    data.with(NoteRow::lay_out_lines);
    let shown = derived("note row shown", move || RowShown {
        row: data.get(),
        marked: marked.get() == Some(key),
        theme: look.with(|look| look.theme),
        paper: look.with(|look| look.paper),
    });
    column((
        action_slot(data, props, key, ActionSlot::Always(0)),
        action_slot(data, props, key, ActionSlot::Always(1)),
        action_slot(data, props, key, ActionSlot::OnHover),
    ))
    .named("note list")
    .hit_kind(HitKind::Control)
    .draw_from(shown, draw_note_row)
    .describe(Role::ListRow, data.map(|row| row.row.first_line.clone()))
    .describe_value(data.map(|row| row.row.second_line.clone().unwrap_or_default()))
    .overlay(
        derived("note row menu open", move || {
            look.with(|look| look.row_menu.as_ref().is_some_and(|menu| menu.row == key))
        }),
        "note row menu",
        NoteRowMenuProps {
            look,
            chosen: props.menu_chosen,
            closed: props.menu_closed,
        },
        note_row_menu,
    )
    .overlay(
        NotesSidebarDialogProps {
            look,
            opener: NotesSidebarDialogOpener::Row(key),
            answered: props.dialog_answered,
        }
        .is_open(),
        "note row dialog",
        NotesSidebarDialogProps {
            look,
            opener: NotesSidebarDialogOpener::Row(key),
            answered: props.dialog_answered,
        },
        notes_sidebar_dialog,
    )
}

fn draw_note_row(shown: &RowShown, context: &DrawContext, display_list: &mut DisplayList) {
    ListRowLook {
        lines: shown.row.lines(),
        marked: shown.marked,
        hovered: context.hovered(),
        trailing_beyond: f32::from(shown.theme.sizes.list_side_inset),
        paper: shown.paper,
        theme: &shown.theme,
    }
    .draw(context.size(), display_list);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActionSlot {
    Always(usize),
    OnHover,
}

impl ActionSlot {
    fn index(self, row: &ListRow) -> Option<usize> {
        match self {
            Self::Always(place) => (row.actions.len() > 1).then_some(place),
            Self::OnHover => (row.actions.len() == 1).then_some(0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct ActionShown {
    action: Option<(interface_kit::RowAction, Rect)>,
    theme: Theme,
}

struct SlotProps<A> {
    data: Reactive<NoteRow>,
    props: NoteListProps<A>,
    key: u64,
    slot: ActionSlot,
}

impl<A> Clone for SlotProps<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for SlotProps<A> {}

type SlotSetUp<A> = fn(SlotProps<A>) -> View<A>;

fn action_slot<A: Clone + 'static>(
    data: Reactive<NoteRow>,
    props: NoteListProps<A>,
    key: u64,
    slot: ActionSlot,
) -> View<A> {
    let (name, set_up): (&'static str, SlotSetUp<A>) = match slot {
        ActionSlot::Always(0) => ("note list restore shown", |slot| {
            row_action_view(slot).named("note list restore")
        }),
        ActionSlot::Always(_) => ("note list delete permanently shown", |slot| {
            row_action_view(slot).named("note list delete permanently")
        }),
        ActionSlot::OnHover => ("note list delete shown", |slot| {
            row_action_view(slot).named("note list delete")
        }),
    };
    let shown = derived(name, move || {
        data.with(|row| slot.index(&row.row).is_some())
    });
    shown_when(
        shown,
        name,
        SlotProps {
            data,
            props,
            key,
            slot,
        },
        set_up,
    )
    .style(whole_area())
}

fn row_action_view<A: Clone + 'static>(slot_props: SlotProps<A>) -> View<A> {
    let SlotProps {
        data,
        props,
        key,
        slot,
    } = slot_props;
    let shown = action_shown(data, props.look, slot);
    let index = match slot {
        ActionSlot::Always(place) => place,
        ActionSlot::OnHover => 0,
    };
    let view = column(())
        .style_from(shown, |shown| {
            placed_at(shown.action.as_ref().map_or(
                Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
                |(_, place)| *place,
            ))
        })
        .draw_from(shown, draw_row_action)
        .hit_kind(HitKind::Control)
        .on_press((props.row_action)(key, index))
        .describe(
            Role::Button,
            shown.map(|shown| {
                shown
                    .action
                    .as_ref()
                    .map(|(action, _)| action.label.clone())
                    .unwrap_or_default()
            }),
        )
        .describe_states_from(shown, |shown| {
            ControlStates::NONE.with_if(
                ControlState::Destructive,
                shown
                    .action
                    .as_ref()
                    .is_some_and(|(action, _)| action.destructive),
            )
        });
    match slot {
        ActionSlot::Always(_) => view,
        ActionSlot::OnHover => view.shown_while_row_hovered(),
    }
}

fn action_shown(
    data: Reactive<NoteRow>,
    look: Reactive<NoteListLook>,
    slot: ActionSlot,
) -> Derived<ActionShown> {
    derived("note row action shown", move || {
        let theme = look.with(|look| look.theme);
        let row = data.with(|row| row.row.clone());
        let size = Size::new(
            f32::from(theme.sizes.list_side_inset).mul_add(
                -2.0,
                look.with(|look| look.region.map_or(0.0, |region| region.size.width)),
            ),
            f32::from(theme.sizes.list_row_height),
        );
        let action = slot.index(&row).and_then(|index| {
            let place = list_row_action_places(&row.actions, size, &theme.sizes)
                .get(index)
                .copied()?;
            Some((row.actions.get(index)?.clone(), place))
        });
        ActionShown { action, theme }
    })
}

fn draw_row_action(shown: &ActionShown, context: &DrawContext, display_list: &mut DisplayList) {
    if let Some((action, _)) = shown.action.as_ref() {
        draw_list_row_action(
            action,
            context.size(),
            context.hovered(),
            &shown.theme,
            display_list,
        );
    }
}

#[derive(Clone, Debug, PartialEq)]
struct WordsShown {
    words: Option<(SidebarWords, Rect)>,
    theme: Theme,
}

fn first_empty_words<A: 'static>(look: Reactive<NoteListLook>) -> View<A> {
    empty_words(derived("note list empty words", move || {
        look.with(|look| WordsShown {
            words: look.empty_words.first().cloned(),
            theme: look.theme,
        })
    }))
    .named("note list empty words")
}

fn second_empty_words<A: 'static>(look: Reactive<NoteListLook>) -> View<A> {
    empty_words(derived("note list empty hint", move || {
        look.with(|look| WordsShown {
            words: look.empty_words.get(1).cloned(),
            theme: look.theme,
        })
    }))
    .named("note list empty hint")
}

fn empty_words<A: 'static>(shown: reactive_values::Derived<WordsShown>) -> View<A> {
    column(())
        .style_from(shown, |shown| {
            placed_at(shown.words.as_ref().map_or(
                Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
                |(_, rect)| *rect,
            ))
        })
        .draw_from(shown, |shown, _, display_list| {
            if let Some((words, _)) = shown.words.as_ref() {
                words.draw(
                    Point::new(0.0, 0.0),
                    TextColours {
                        ink: shown.theme.secondary_ink,
                        highlight: shown.theme.label_highlight,
                    },
                    display_list,
                );
            }
        })
        .describe(
            Role::Text,
            shown.map(|shown| {
                shown
                    .words
                    .as_ref()
                    .map(|(words, _)| words.words().to_owned())
                    .unwrap_or_default()
            }),
        )
        .describe_in(NOTES_SIDEBAR)
}

pub(super) const fn whole_area() -> Style {
    Style {
        width: Length::Fill,
        height: Length::Fill,
        placing: Placing::At(Point::new(0.0, 0.0)),
        ..Style::COLUMN
    }
}

pub(super) const fn placed_at(rect: Rect) -> Style {
    Style {
        width: Length::Fixed(rect.size.width),
        height: Length::Fixed(rect.size.height),
        placing: Placing::At(rect.origin),
        ..Style::COLUMN
    }
}
