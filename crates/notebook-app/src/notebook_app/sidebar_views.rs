use host_contract::HitKind;
use interface_kit::{
    DrawnSidebarPanel, Pane, PanesPlace, Role, SidePanelsPlace, View, column, component, panes,
    side_panels,
};
use notebook_info_sidebar::{
    HeaderNote, InfoSidebarLook, InfoSidebarProps, NoteActionsEvents, info_sidebar,
};
use notebook_notes_sidebar::{
    NoteListLook, NoteListProps, NoteRow, NoteRowPress, NotesFound, NotesSidebarButton,
    NotesSidebarLook, NotesSidebarProps, SwitcherLook, notes_sidebar,
};
use std::rc::Rc;

use reactive_values::{Reactive, Readable, Worker, worker_on};

use super::chrome_values::ChromeValues;
use super::notebook_view_leaf::NotebookViewValues;
use super::sidebar_chrome::{FadedChrome, SidebarButtonValues, SidebarEdgeValues};
use super::{AppNews, RootValues, WHOLE_AREA};
use crate::interface_values::InterfaceValues;
use crate::shell::{
    ControlUsedByKey, INFO_SIDEBAR, SearchAsked, SearchRequestWaiting, ask_for_search,
};

#[derive(Clone, Copy)]
struct SidebarValues {
    notes_sidebar: Reactive<NotesSidebarLook>,
    search_text: Reactive<String>,
    notebook_switcher: Reactive<SwitcherLook>,
    note_list: Reactive<NoteListLook>,
    note_rows: Reactive<Vec<NoteRow>>,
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
            notes_sidebar: values.notes_sidebar,
            search_text: values.interface.search_text,
            notebook_switcher: values.notebook_switcher,
            note_list: values.note_list,
            note_rows: values.note_rows,
            notes_found: values.notes_found,
            marked_note_row: values.marked_note_row,
            revealed_note_row: values.revealed_note_row,
            glided_note_row: values.glided_note_row,
            note_list_offset: values.note_list_offset,
            info_sidebar_look: values.info_sidebar_look,
            info_sidebar_notes: values.info_sidebar_notes,
        }
    }

    fn notes_sidebar_views(self) -> View<AppNews> {
        let props = NotesSidebarProps {
            look: self.notes_sidebar,
            pressed: |button| match button {
                NotesSidebarButton::NewNote => AppNews::NewNoteInHeader,
                NotesSidebarButton::NoteOrder => AppNews::NoteOrderInHeader,
                NotesSidebarButton::NotebookSwitcher => AppNews::NotebookSwitcherPressed,
            },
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
                menu_chosen: AppNews::NotesSidebarMenuChose,
                menu_closed: || AppNews::NotesSidebarMenuClosed,
                dialog_answered: AppNews::NotesSidebarDialogAnswered,
                row_swiped: |row| AppNews::NoteRowPressed(NoteRowPress::Swiped(row)),
                row_action: |row, action| {
                    AppNews::NoteRowPressed(NoteRowPress::Action { row, action })
                },
            },
        };
        component("notes sidebar", props, notes_sidebar).named("notes sidebar views")
    }

    fn info_sidebar_views(self) -> View<AppNews> {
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
        };
        component("info sidebar", props, info_sidebar).named("info sidebar views")
    }
}

#[derive(Clone, Copy)]
pub(super) struct StripProps {
    sidebars: SidebarValues,
    place: PanesPlace,
    notebook_view: NotebookViewValues,
    chrome: ChromeValues,
}

#[derive(Clone, Copy)]
pub(super) struct SidePanelsProps {
    sidebars: SidebarValues,
    place: Reactive<SidePanelsPlace>,
    notes_panel: FadedChrome<DrawnSidebarPanel>,
    info_panel: FadedChrome<DrawnSidebarPanel>,
    notes_button: SidebarButtonValues,
    info_button: SidebarButtonValues,
    notes_edge: SidebarEdgeValues,
    info_edge: SidebarEdgeValues,
}

pub(super) const fn strip_props(values: &RootValues) -> StripProps {
    StripProps {
        sidebars: SidebarValues::of(values),
        place: values.strip_place,
        notebook_view: values.notebook_view,
        chrome: values.chrome,
    }
}

pub(super) const fn side_panels_props(values: &RootValues) -> SidePanelsProps {
    SidePanelsProps {
        sidebars: SidebarValues::of(values),
        place: values.side_panels_place,
        notes_panel: values.sidebar_chrome.notes_panel,
        info_panel: values.sidebar_chrome.info_panel,
        notes_button: values.sidebar_chrome.notes_button,
        info_button: values.sidebar_chrome.info_button,
        notes_edge: values.sidebar_chrome.notes_edge,
        info_edge: values.sidebar_chrome.info_edge,
    }
}

pub(super) fn strip_panes(props: &StripProps) -> View<AppNews> {
    let [notes_share, notebook_share, info_share] = crate::shell::STRIP_SHARES;
    panes(
        props.place,
        vec![
            Pane {
                name: "strip notes sidebar",
                share: notes_share,
                view: described_side_pane(
                    notebook_notes_sidebar::NOTES_SIDEBAR.control,
                    "Notes Sidebar",
                    props.sidebars.notes_sidebar_views(),
                ),
            },
            Pane {
                name: "strip notebook view",
                share: notebook_share,
                view: column(vec![
                    props.notebook_view.view_in_pane(),
                    props.chrome.strip_bottom_view(),
                ])
                .style(WHOLE_AREA),
            },
            Pane {
                name: "strip info sidebar",
                share: info_share,
                view: described_side_pane(
                    crate::shell::INFO_SIDEBAR.control,
                    "Info Sidebar",
                    props.sidebars.info_sidebar_views(),
                ),
            },
        ],
    )
}

fn described_side_pane(
    name: &'static str,
    label: &'static str,
    sidebar_views: View<AppNews>,
) -> View<AppNews> {
    column((sidebar_views,))
        .named(name)
        .style(WHOLE_AREA)
        .describe(Role::Group, label)
        .described_where_shown()
}

pub(super) fn beside_panels(props: &SidePanelsProps) -> View<AppNews> {
    column(vec![
        side_panels(
            props.place,
            described_side_pane(
                notebook_notes_sidebar::NOTES_SIDEBAR.control,
                "Notes Sidebar",
                column(vec![
                    props.notes_panel.view("notes sidebar panel drawing"),
                    props.sidebars.notes_sidebar_views(),
                ])
                .style(WHOLE_AREA),
            )
            .hit_kind(HitKind::Control),
            column(Vec::new()),
            described_side_pane(
                INFO_SIDEBAR.control,
                "Info Sidebar",
                column(vec![
                    props.info_panel.view("info sidebar panel drawing"),
                    props.sidebars.info_sidebar_views(),
                ])
                .style(WHOLE_AREA),
            )
            .hit_kind(HitKind::Control),
        ),
        props.notes_edge.view(),
        props.info_edge.view(),
        props.notes_button.view(),
        props.info_button.view(),
    ])
    .style(WHOLE_AREA)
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
