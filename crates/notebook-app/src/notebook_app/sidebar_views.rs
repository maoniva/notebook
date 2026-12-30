use host_contract::{HitKind, HostTime, PointerEvent};
use interface_kit::{
    Pane, Role, SidePanelsPlace, Style, View, column, component, panes, side_panels,
};
use notebook_editor::{Sidebar, SidebarArrangement};
use notebook_info_sidebar::{
    HeaderNote, InfoSidebarLook, InfoSidebarProps, NoteActionsEvents, info_sidebar_beside,
    info_sidebar_on_strip,
};
use notebook_notes_sidebar::{
    NoteListLook, NoteListProps, NoteRow, NoteRowPress, NotesFound, NotesSidebarLook,
    NotesSidebarProps, SwitcherLook, notes_sidebar_beside, notes_sidebar_on_strip,
};
use std::rc::Rc;

use reactive_values::{Derived, Reactive, Readable, Worker, worker_on};

use super::new_note_control_view::NewNoteControlValues;
use super::notebook_view_leaf::NotebookViewValues;
use super::sidebar_chrome::SidebarChromeValues;
use super::strip_values::StripValues;
use super::{AppNews, RootValues};
use crate::interface_values::InterfaceValues;
use crate::shell::{
    ControlUsedByKey, INFO_SIDEBAR, SearchAsked, SearchRequestWaiting, ask_for_search,
};

#[derive(Clone, Copy)]
struct SidebarValues {
    notes_sidebar: Derived<NotesSidebarLook>,
    search_text: Reactive<String>,
    notebook_switcher: Derived<SwitcherLook>,
    note_list: Derived<NoteListLook>,
    note_rows: Derived<Vec<NoteRow>>,
    notes_found: Worker<NotesFound>,
    marked_note_row: Reactive<Option<u64>>,
    revealed_note_row: Reactive<Option<interface_kit::RowReveal>>,
    glided_note_row: Reactive<Option<interface_kit::RowGlide>>,
    note_list_offset: Reactive<f64>,
    info_sidebar_look: Reactive<InfoSidebarLook>,
    info_sidebar_notes: Reactive<Vec<HeaderNote>>,
}

impl SidebarValues {
    const fn of(values: &RootValues) -> Self {
        Self {
            notes_sidebar: values.notes_sidebar.look,
            search_text: values.interface.search_text,
            notebook_switcher: values.notes_sidebar.notebook_switcher,
            note_list: values.note_list.look,
            note_rows: values.note_list.rows,
            notes_found: values.notes_found,
            marked_note_row: values.marked_note_row,
            revealed_note_row: values.revealed_note_row,
            glided_note_row: values.glided_note_row,
            note_list_offset: values.note_list_offset,
            info_sidebar_look: values.info_sidebar_look,
            info_sidebar_notes: values.info_sidebar_notes,
        }
    }

    fn notes_sidebar_views(self, arrangement: SidebarArrangement) -> View<AppNews> {
        let props = NotesSidebarProps {
            look: self.notes_sidebar,
            pressed: AppNews::NotesSidebarButtonPressed,
            used_by_key: |button| {
                AppNews::ControlUsedByKey(ControlUsedByKey::ButtonOfNotesSidebar(button))
            },
            search_text: self.search_text,
            search_edited: AppNews::SearchEdited,
            search_finished: AppNews::SearchFinished,
            switcher: self.notebook_switcher,
            note_list: NoteListProps {
                look: self.note_list,
                rows: self.note_rows,
                found: self.notes_found,
                marked: self.marked_note_row,
                revealed: self.revealed_note_row,
                glided: self.glided_note_row,
                offset: self.note_list_offset,
                row_pressed: |row| AppNews::NoteRowPressed(NoteRowPress::Row(row)),
                row_menu_wanted: |row, at| AppNews::NoteRowPressed(NoteRowPress::Menu { row, at }),
                drag_begun: || AppNews::NoteListDragBegun,
                menu_chosen: AppNews::NotesSidebarMenuChose,
                menu_closed: || AppNews::NotesSidebarMenuClosed,
                dialog_answered: AppNews::NotesSidebarDialogAnswered,
                row_swiped: |row| AppNews::NoteRowPressed(NoteRowPress::Swiped(row)),
                row_action: |row, action| {
                    AppNews::NoteRowPressed(NoteRowPress::Action { row, action })
                },
            },
        };
        component(
            "notes sidebar",
            props,
            match arrangement {
                SidebarArrangement::Beside => notes_sidebar_beside,
                SidebarArrangement::Strip => notes_sidebar_on_strip,
            },
        )
        .named("notes sidebar views")
    }

    fn info_sidebar_views(self, arrangement: SidebarArrangement) -> View<AppNews> {
        let props = InfoSidebarProps {
            look: self.info_sidebar_look,
            notes: self.info_sidebar_notes,
            dates_pressed: || AppNews::DatesPressed,
            note_actions_pressed: AppNews::NoteActionsPressed,
            note_actions_used_by_key: |note| {
                AppNews::ControlUsedByKey(ControlUsedByKey::NoteActions(note))
            },
            described_in: INFO_SIDEBAR,
            note_actions: NoteActionsEvents {
                chosen: AppNews::NoteActionChose,
                closed: || AppNews::NoteActionsClosed,
                cancelled: || AppNews::WrittenDateCancelled,
                day_set: AppNews::WrittenDaySet,
                answered: AppNews::NoteActionsDialogAnswered,
            },
            control_pressed: AppNews::InfoSidebarControlPressed,
        };
        component(
            "info sidebar",
            props,
            match arrangement {
                SidebarArrangement::Beside => info_sidebar_beside,
                SidebarArrangement::Strip => info_sidebar_on_strip,
            },
        )
        .named("info sidebar views")
    }
}

#[derive(Clone, Copy)]
pub(super) struct StripProps {
    sidebars: SidebarValues,
    strip: StripValues,
    pan_may_start: Reactive<bool>,
    notebook_view: NotebookViewValues,
    new_note_control: NewNoteControlValues,
}

#[derive(Clone, Copy)]
pub(super) struct SidePanelsProps {
    sidebars: SidebarValues,
    place: SidePanelsPlace,
    chrome: SidebarChromeValues,
}

pub(super) const fn strip_props(values: &RootValues) -> StripProps {
    StripProps {
        sidebars: SidebarValues::of(values),
        strip: values.strip,
        pan_may_start: values.strip_pan_may_start,
        notebook_view: values.notebook_view,
        new_note_control: values.new_note_control,
    }
}

pub(super) const fn side_panels_props(values: &RootValues) -> SidePanelsProps {
    SidePanelsProps {
        sidebars: SidebarValues::of(values),
        place: values.side_panels_place,
        chrome: values.sidebar_chrome,
    }
}

pub(super) fn strip_panes(props: &StripProps) -> View<AppNews> {
    panes(
        props.strip.place,
        vec![
            Pane {
                name: "strip notes sidebar",
                view: described_sidebar(
                    Sidebar::Notes,
                    props
                        .sidebars
                        .notes_sidebar_views(SidebarArrangement::Strip),
                ),
            },
            Pane {
                name: "strip notebook view",
                view: column(vec![
                    props.notebook_view.view_in_pane(),
                    props.new_note_control.view_in_pane(),
                    props.strip.bottom_fade_view(),
                ])
                .style(Style::WHOLE_AREA),
            },
            Pane {
                name: "strip info sidebar",
                view: described_sidebar(
                    Sidebar::Info,
                    props.sidebars.info_sidebar_views(SidebarArrangement::Strip),
                ),
            },
        ],
    )
    .panned_by_finger(
        props.pan_may_start,
        |_, time| AppNews::StripPanStarted(time),
        AppNews::StripSettled,
    )
}

fn described_sidebar(sidebar: Sidebar, sidebar_views: View<AppNews>) -> View<AppNews> {
    let (name, label) = match sidebar {
        Sidebar::Notes => (
            notebook_notes_sidebar::NOTES_SIDEBAR.control,
            "Notes Sidebar",
        ),
        Sidebar::Info => (INFO_SIDEBAR.control, "Info Sidebar"),
    };
    column((sidebar_views,))
        .named(name)
        .style(Style::WHOLE_AREA)
        .hit_kind(HitKind::Control)
        .bare_paper()
        .describe(Role::Group, label)
        .described_where_shown()
}

pub(super) fn beside_panels(props: &SidePanelsProps) -> View<AppNews> {
    let chrome = props.chrome;
    column(vec![
        side_panels(
            props.place,
            described_desktop_sidebar(
                Sidebar::Notes,
                vec![
                    chrome.notes_panel.view("notes sidebar panel drawing"),
                    props
                        .sidebars
                        .notes_sidebar_views(SidebarArrangement::Beside),
                ],
            ),
            column(Vec::new()),
            described_desktop_sidebar(
                Sidebar::Info,
                vec![
                    chrome.info_panel.view("info sidebar panel drawing"),
                    props
                        .sidebars
                        .info_sidebar_views(SidebarArrangement::Beside),
                ],
            ),
            AppNews::SidebarEdgePointer,
        ),
        chrome.notes_button.view(),
        chrome.info_button.view(),
    ])
    .style(Style::WHOLE_AREA)
}

fn described_desktop_sidebar(sidebar: Sidebar, sidebar_views: Vec<View<AppNews>>) -> View<AppNews> {
    described_sidebar(sidebar, column(sidebar_views).style(Style::WHOLE_AREA))
        .on_pointer(desktop_sidebar_pointer)
}

pub(super) const fn desktop_sidebar_pointer(_: PointerEvent, _: HostTime) -> AppNews {
    AppNews::DesktopSidebarTookPointer
}

pub(super) fn make_search(
    interface: &InterfaceValues,
    asked_again: Reactive<u64>,
    waiting: &SearchRequestWaiting,
) -> Worker<NotesFound> {
    let (text, notebook, note_order) = (
        interface.search_text,
        interface.current_notebook,
        interface.note_order,
    );
    let waiting = Rc::clone(waiting);
    worker_on(
        "note list search",
        move || SearchAsked {
            text: text.get(),
            notebook: notebook.get(),
            note_order: note_order.get(),
            asked_again: asked_again.get(),
        },
        move |request| ask_for_search(&waiting, request),
    )
}
