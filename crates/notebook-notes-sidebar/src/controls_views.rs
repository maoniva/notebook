use drawing::DisplayList;
use geometry::Rect;
use host_contract::HitKind;
use interface_kit::{
    ControlId, DrawContext, FingerRestForMenu, FloatingControlDrawing, Picture, PictureStep, Role,
    TextFieldEvents, View, column, draw_floating_label, opens_menu, presses_button, shown_when,
    text_field_following,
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

/// The notes sidebar controls over the sidebar's foot, with the paper the note list fades into under them and, above
/// the search field, how many notes the search found.
pub fn notes_sidebar_controls<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let look = props.look;
    let switcher = props.switcher;
    column(vec![
        controls_fade(look),
        in_search_mode(props, SearchMode::Off, "search button shown", search_button),
        in_search_mode(props, SearchMode::On, "search field shown", search_field),
        shown_when(
            look.map(|look| search_count(look).is_some()),
            "search count shown",
            props,
            search_count_label,
        )
        .style(WHOLE_AREA),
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
            let grown = look.controls.map_or(0.0, |controls| controls.search_grown);
            draw_control(
                look,
                PLUS,
                grown * PLUS_TURNED_TO_CLOSE,
                context,
                display_list,
            );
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

fn search_count(look: &NotesSidebarLook) -> Option<String> {
    look.controls?.search_count()
}

fn search_count_label<A: Clone + 'static>(props: NotesSidebarProps<A>) -> View<A> {
    let look = props.look;
    column(())
        .named("search count")
        .style_from(look, |look| {
            placed_at(
                look.controls
                    .and_then(|controls| controls.search_count_place()),
            )
        })
        .draw_from(look, |look, _, display_list| {
            if let Some((controls, count)) = look.controls.zip(search_count(look)) {
                draw_floating_label(&count, &controls.theme, display_list);
            }
        })
        .describe(
            Role::Text,
            look.map(|look| search_count(look).unwrap_or_default()),
        )
        .described_where_shown()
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
        .describe_value(switcher.map(SwitcherLook::counted))
        .describe_states_from(switcher, SwitcherLook::states)
        .describe_in(NOTES_SIDEBAR)
        .with_menu(props, NotesSidebarMenuOpener::NotebookSwitcher)
        .with_dialog(props, NotesSidebarDialogOpener::NotebookSwitcher)
}
