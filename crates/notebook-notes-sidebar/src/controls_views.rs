use drawing::{DisplayItem, DisplayList, Group};
use geometry::{Rect, Vector};
use host_contract::HitKind;
use interface_kit::{
    ControlId, DrawContext, FingerRestForMenu, FloatingControlDrawing, Picture, PictureStep, Role,
    TextFieldEvents, View, column, opens_menu, presses_button, shown_when, text_field_following,
};
use notebook_editor::SearchMode;
use reactive_values::{Derived, Readable, derived};

use crate::SwitcherLook;
use crate::controls::{CLOSE_SEARCH_BUTTON, NEW_NOTE_BUTTON, NotesSidebarControls, SEARCH_BUTTON};
use crate::search_field::{MAGNIFYING_GLASS, SEARCH_FIELD, SEARCH_LABEL, search_field_look};
use crate::sidebar_dialogs::NotesSidebarDialogOpener;
use crate::sidebar_menus::NotesSidebarMenuOpener;
use crate::sidebar_views::{
    NOTES_SIDEBAR, NotesSidebarButton, NotesSidebarLook, NotesSidebarProps, WHOLE_AREA,
    WithOverlays, placed_at,
};
use crate::theme::PLUS_TURNED_TO_CLOSE;

const NEW_NOTE_LABEL: &str = "New Note";

const CLOSE_SEARCH_LABEL: &str = "Close Search";

const PLUS: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(12.0, 4.0),
        PictureStep::LineTo(12.0, 20.0),
        PictureStep::MoveTo(4.0, 12.0),
        PictureStep::LineTo(20.0, 12.0),
    ],
};

/// The notes sidebar controls over the sidebar's foot, with the paper the note list fades into under them.
pub fn notes_sidebar_controls<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let look = props.look;
    let switcher = props.switcher;
    column(vec![
        controls_fade(look),
        in_search_mode(props, SearchMode::Off, "search button shown", search_button),
        in_search_mode(props, SearchMode::On, "search field shown", search_field),
        column(())
            .named("notebook switcher drawing")
            .style(WHOLE_AREA)
            .draw_from(switcher, |switcher, _, display_list| {
                switcher.draw(display_list);
            }),
        shown_when(
            switcher.map(SwitcherLook::can_be_pressed),
            "notebook switcher shown",
            props,
            notebook_switcher,
        )
        .style(WHOLE_AREA),
        in_search_mode(
            props,
            SearchMode::Off,
            "notes sidebar new note shown",
            new_note_button,
        ),
        in_search_mode(
            props,
            SearchMode::On,
            "notes sidebar close search shown",
            close_search_button,
        ),
    ])
    .named("notes sidebar controls")
    .style(WHOLE_AREA)
}

fn in_search_mode<A: Clone + 'static>(
    props: NotesSidebarProps<A>,
    search_mode: SearchMode,
    name: &'static str,
    control: fn(NotesSidebarProps<A>) -> View<A>,
) -> View<A> {
    let look = props.look;
    let in_mode = derived("search mode of a control", move || {
        look.with(|look| {
            look.controls
                .is_some_and(|controls| controls.search_mode == search_mode)
        })
    });
    shown_when(in_mode, name, props, control).style(WHOLE_AREA)
}

fn controls_fade<A: 'static>(look: Derived<NotesSidebarLook>) -> View<A> {
    column(())
        .named("notes sidebar controls fade")
        .style_from(look, |look| {
            placed_at(place_of(look, |controls| controls.fade().place()))
        })
        .draw_from(look, |look, _, display_list| {
            if let Some(controls) = look.controls {
                controls.fade().draw(display_list);
            }
        })
}

fn place_of(
    look: &NotesSidebarLook,
    place: impl FnOnce(&NotesSidebarControls) -> Rect,
) -> Option<Rect> {
    look.controls.as_ref().map(place)
}

fn round_control<A: Clone + 'static>(
    props: NotesSidebarProps<A>,
    button: NotesSidebarButton,
    id: ControlId,
    label: &'static str,
) -> View<A> {
    column(())
        .named(id.control)
        .hit_kind(HitKind::Control)
        .on_release((props.pressed)(button))
        .on_keys(presses_button, (props.used_by_key)(button))
        .describe(Role::Button, label)
        .described_where_shown()
        .describe_in(NOTES_SIDEBAR)
}

fn search_button<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    round_control(
        props,
        NotesSidebarButton::Search,
        SEARCH_BUTTON,
        SEARCH_LABEL,
    )
    .style_from(props.look, |look| {
        placed_at(place_of(look, NotesSidebarControls::search))
    })
    .draw_from(props.look, |look, context, display_list| {
        draw_control(look, MAGNIFYING_GLASS, 0.0, context, display_list);
    })
}

fn new_note_button<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    trailing_control(
        props,
        NotesSidebarButton::NewNote,
        NEW_NOTE_BUTTON,
        NEW_NOTE_LABEL,
    )
}

fn close_search_button<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    trailing_control(
        props,
        NotesSidebarButton::CloseSearch,
        CLOSE_SEARCH_BUTTON,
        CLOSE_SEARCH_LABEL,
    )
}

fn trailing_control<A: Clone + 'static>(
    props: NotesSidebarProps<A>,
    button: NotesSidebarButton,
    id: ControlId,
    label: &'static str,
) -> View<A> {
    round_control(props, button, id, label)
        .style_from(props.look, |look| {
            placed_at(place_of(look, NotesSidebarControls::new_note))
        })
        .draw_from(props.look, |look, context, display_list| {
            let turned = look.controls.map_or(0.0, |controls| controls.plus_turned());
            draw_control(look, PLUS, turned, context, display_list);
        })
}

fn draw_control(
    look: &NotesSidebarLook,
    picture: Picture,
    picture_turned: f32,
    context: &DrawContext,
    display_list: &mut DisplayList,
) {
    if let Some(controls) = look.controls {
        FloatingControlDrawing {
            size: context.size(),
            picture,
            picture_turned,
            on: false,
            held: context.held(),
        }
        .draw(&controls.theme, display_list);
    }
}

impl NotesSidebarControls {
    /// Adds the search button, the notebook switcher as `switcher` shows it and the new note button to a display list,
    /// each where it lies as far as the search button has grown, none of them pressed, as they look outside search
    /// mode: for a renderer's warm-up.
    pub fn draw_still(&self, switcher: &SwitcherLook, display_list: &mut DisplayList) {
        let mut draw_round = |place: Rect, picture, picture_turned| {
            let mut control = DisplayList::new();
            FloatingControlDrawing {
                size: place.size,
                picture,
                picture_turned,
                on: false,
                held: false,
            }
            .draw(&self.theme, &mut control);
            let offset = Vector::new(place.origin.x, place.origin.y);
            display_list.push(DisplayItem::Group(Group::new(control).moved(offset)));
        };
        draw_round(self.search(), MAGNIFYING_GLASS, 0.0);
        draw_round(self.new_note(), PLUS, self.plus_turned());
        switcher.draw(display_list);
    }

    fn plus_turned(&self) -> f32 {
        self.search_grown * PLUS_TURNED_TO_CLOSE
    }
}

fn search_field<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    text_field_following(
        SEARCH_FIELD.control,
        SEARCH_LABEL,
        search_field_look(),
        TextFieldEvents {
            edited: props.search_edited,
            finished: props.search_finished,
        },
        props.search_text,
    )
    .style_from(props.look, |look| {
        placed_at(place_of(look, NotesSidebarControls::search))
    })
    .describe_in(NOTES_SIDEBAR)
}

fn notebook_switcher<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let switcher = props.switcher;
    column(())
        .named("notebook switcher")
        .style_from(switcher, |switcher| placed_at(switcher.rect()))
        .draw_from(switcher, |switcher, context, display_list| {
            if context.held() {
                switcher.draw_held(display_list);
            }
        })
        .hit_kind(HitKind::Control)
        .on_press_or_finger_release((props.pressed)(NotesSidebarButton::NotebookSwitcher))
        .shown_held_by_a_finger_only()
        .opens_menu_under_a_resting_finger(FingerRestForMenu::OnAStillButton)
        .on_keys(
            opens_menu,
            (props.used_by_key)(NotesSidebarButton::NotebookSwitcher),
        )
        .describe(Role::MenuButton, switcher.map(SwitcherLook::name))
        .describe_states_from(switcher, SwitcherLook::states)
        .describe_in(NOTES_SIDEBAR)
        .with_menu(props, NotesSidebarMenuOpener::NotebookSwitcher)
        .with_dialog(props, NotesSidebarDialogOpener::NotebookSwitcher)
}
