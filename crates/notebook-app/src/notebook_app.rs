use std::cell::{Ref, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use geometry::Point;
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostEventKind, HostRequest,
    HostTime, PointerEvent, TextInputDocument, ThreadWaker, WindowPlace,
};
use interface_kit::{
    CalendarDay, ControlDescriptions, DescribesControls, DialogAnswer, FieldEnd, KitApp, KitParts,
    Length, OverlayOfViews, Placing, RowGlide, RowReveal, SidePanelsEdgePointer, SidePanelsPlace,
    Style, View, column, component, current_event_time, panes_place, shown_when, side_panels_place,
};
use notebook_info_sidebar::{HeaderNote, InfoSidebarLook, NoteActionsItem};
use notebook_model::{NoteId, Time};
use notebook_notes_sidebar::{NoteRowPress, NotesFound, NotesSidebarMenuItem};
use notebook_settings_pane::SettingsPaneAction;
use notebook_store::Storage;
use notebook_toolbar::toolbar_views;
use reactive_values::{Reactive, Worker};

use crate::interface_values::{InterfaceValues, make_interface_values};
use crate::shell::{NotebookShell, SearchRequestWaiting, SpellingMenuItem, is_taken_by_the_app};
use appearance_preview_leaf::settings_pane_with_appearance_preview;
use sidebar_chrome::{SidePanelsSources, SidebarChromeValues};
use toolbar_values::ToolbarValues;
pub use value_stamps::KeptValuesChangedAt;

mod appearance_preview_leaf;
mod covered_top_value;
mod host_values;
mod new_note_control_view;
mod note_list_values;
mod notebook_view_leaf;
mod notes_sidebar_values;
mod readers;
mod settings_events;
mod settings_values;
mod sidebar_chrome;
mod sidebar_views;
mod spelling_menu_value;
mod stamping;
mod strip_values;
mod text_input;
mod toolbar_values;
mod value_stamps;
mod warm_up_dialog;

type SharedShell = Rc<RefCell<NotebookShell>>;

#[derive(Clone, Copy, Debug)]
struct RootValues {
    interface: InterfaceValues,
    settings: settings_values::SettingsValues,
    notes_sidebar: notes_sidebar_values::NotesSidebarValues,
    note_list: note_list_values::NoteListValues,
    marked_note_row: Reactive<Option<u64>>,
    revealed_note_row: Reactive<Option<RowReveal>>,
    glided_note_row: Reactive<Option<RowGlide>>,
    note_list_offset: Reactive<f64>,
    search_asked_again: Reactive<u64>,
    notes_found: Worker<NotesFound>,
    info_sidebar_look: Reactive<InfoSidebarLook>,
    info_sidebar_notes: Reactive<Vec<HeaderNote>>,
    spelling_menu: spelling_menu_value::SpellingMenuValue,
    warm_up_dialog: warm_up_dialog::WarmUpDialogValue,
    host: host_values::HostValues,
    strip: strip_values::StripValues,
    strip_pan_may_start: Reactive<bool>,
    sidebars_beside: Reactive<bool>,
    side_panels_place: SidePanelsPlace,
    sidebar_chrome: SidebarChromeValues,
    toolbar: ToolbarValues,
    notebook_view: notebook_view_leaf::NotebookViewValues,
    covered_top: covered_top_value::CoveredTopValue,
    new_note_control: new_note_control_view::NewNoteControlValues,
}

#[derive(Clone, Debug)]
enum AppNews {
    Event(HostEvent),
    ActionOffTheNotebookView(notebook_editor::NamedAction),
    NewNoteInHeader,
    NoteOrderInHeader,
    AppearanceInHeader,
    NotebookSwitcherPressed,
    SidebarButtonPressed(notebook_editor::Sidebar),
    SidebarEdgePointer(SidePanelsEdgePointer),
    DesktopSidebarTookPointer,
    ControlUsedByKey(crate::shell::ControlUsedByKey),
    NewNoteControlPressed,
    NoteRowPressed(NoteRowPress),
    NotesSidebarMenuChose(NotesSidebarMenuItem),
    NotesSidebarMenuClosed,
    NotesSidebarDialogAnswered(DialogAnswer),
    SpellingMenuChose(SpellingMenuItem),
    SpellingMenuClosed,
    SearchEdited(String),
    SearchFinished(FieldEnd),
    DatesPressed,
    NoteActionsPressed(NoteId),
    NoteActionChose(NoteActionsItem),
    NoteActionsClosed,
    WrittenDateCancelled,
    WrittenDaySet(CalendarDay),
    NoteActionsDialogAnswered(DialogAnswer),
    ToolbarControlPressed(&'static str),
    EditMenuAsked,
    AnyPointer(PointerEvent, HostTime),
    StripPanStarted(HostTime),
    StripSettled(usize, HostTime),
    SettingsPane(SettingsPaneAction),
}

impl From<SettingsPaneAction> for AppNews {
    fn from(action: SettingsPaneAction) -> Self {
        Self::SettingsPane(action)
    }
}

fn make_values(shell: &SharedShell) -> RootValues {
    let note_list_offset = shell.borrow_mut().keep_note_list_offset();
    let interface = make_interface_values(shell.borrow().interface_model());
    let settings = settings_values::SettingsValues::of(&shell.borrow());
    let search_asked_again =
        Reactive::new("search asked again", shell.borrow().search_asked_again());
    let waiting = SearchRequestWaiting::default();
    let notes_found = sidebar_views::make_search(&interface, search_asked_again, &waiting);
    shell.borrow_mut().keep_search(notes_found, waiting);
    let strip_place = panes_place("strip shift", &crate::shell::STRIP_SHARES);
    shell.borrow_mut().keep_strip_place(strip_place);
    let side_panels_place = side_panels_place(crate::shell::side_panels_sizes());
    shell.borrow_mut().keep_side_panels_place(side_panels_place);
    let host = host_values::HostValues::of(&shell.borrow());
    let strip = strip_values::StripValues::of(&shell.borrow(), strip_place, host);
    let sidebars_beside = Reactive::new("sidebars beside", shell.borrow().sidebars_beside());
    let toolbar = ToolbarValues::of(shell, host);
    let note_list = note_list_values::NoteListValues::of(shell, interface.search_text, host, strip);
    RootValues {
        interface,
        settings,
        notes_sidebar: notes_sidebar_values::NotesSidebarValues::of(shell, note_list, host, strip),
        note_list,
        marked_note_row: Reactive::new("marked note row", shell.borrow().marked_note_row()),
        revealed_note_row: Reactive::new("revealed note row", shell.borrow().revealed_note_row()),
        glided_note_row: Reactive::new("glided note row", shell.borrow().glided_note_row()),
        note_list_offset,
        search_asked_again,
        notes_found,
        info_sidebar_look: Reactive::new("info sidebar look", shell.borrow().info_sidebar_look()),
        info_sidebar_notes: Reactive::new(
            "info sidebar notes",
            shell.borrow().info_sidebar_notes().to_vec(),
        ),
        spelling_menu: spelling_menu_value::SpellingMenuValue::new(),
        warm_up_dialog: warm_up_dialog::WarmUpDialogValue::new(),
        host,
        strip,
        strip_pan_may_start: Reactive::new(
            "strip pan may start",
            shell.borrow().strip_pan_may_start(),
        ),
        sidebars_beside,
        side_panels_place,
        sidebar_chrome: SidebarChromeValues::of(
            &shell.borrow(),
            SidePanelsSources {
                sidebars_beside,
                place: side_panels_place,
                paper: host.paper,
            },
        ),
        toolbar,
        notebook_view: notebook_view_leaf::NotebookViewValues::of(shell, host, settings),
        covered_top: covered_top_value::CoveredTopValue::of(host),
        new_note_control: new_note_control_view::NewNoteControlValues::of(&shell.borrow()),
    }
}

fn apply(shell: SharedShell, action: AppNews) -> SharedShell {
    shell.borrow_mut().note_event_time(current_event_time());
    match action {
        AppNews::Event(event) => {
            let _ = shell.borrow_mut().take_app_event(&event);
        }
        AppNews::ActionOffTheNotebookView(action) => shell
            .borrow_mut()
            .run_action_off_the_notebook_view(action, current_event_time()),
        AppNews::NewNoteInHeader => shell.borrow_mut().press_new_note_in_header(),
        AppNews::AppearanceInHeader => shell.borrow_mut().press_appearance_in_header(),
        AppNews::NoteOrderInHeader => shell.borrow_mut().press_note_order_in_header(),
        AppNews::NotebookSwitcherPressed => shell.borrow_mut().press_notebook_switcher(),
        AppNews::SidebarButtonPressed(sidebar) => shell.borrow_mut().press_sidebar_button(sidebar),
        AppNews::SidebarEdgePointer(edge) => shell.borrow_mut().follow_sidebar_edge_pointer(&edge),
        AppNews::DesktopSidebarTookPointer => {}
        AppNews::ControlUsedByKey(control) => shell.borrow_mut().use_control_by_key(control),
        AppNews::NewNoteControlPressed => shell.borrow_mut().press_new_note_control(),
        AppNews::NoteRowPressed(press) => shell.borrow_mut().press_note_row(press),
        AppNews::NotesSidebarMenuChose(item) => {
            shell.borrow_mut().choose_in_notes_sidebar_menu(item);
        }
        AppNews::NotesSidebarMenuClosed => shell.borrow_mut().forget_notes_sidebar_menus(),
        AppNews::SpellingMenuChose(item) => shell.borrow_mut().choose_in_spelling_menu(item),
        AppNews::SpellingMenuClosed => shell.borrow_mut().forget_spelling_menu(),
        AppNews::NotesSidebarDialogAnswered(answer) => {
            shell.borrow_mut().answer_notes_sidebar_dialog(&answer);
        }
        AppNews::SearchEdited(text) => shell.borrow_mut().edit_search(text),
        AppNews::SearchFinished(end) => shell.borrow_mut().finish_search(end),
        AppNews::DatesPressed => shell.borrow_mut().press_dates(),
        AppNews::NoteActionsPressed(note) => shell.borrow_mut().press_note_actions(note),
        AppNews::NoteActionChose(item) => shell.borrow_mut().choose_note_action(item),
        AppNews::NoteActionsClosed => shell.borrow_mut().close_note_actions_menu(),
        AppNews::WrittenDateCancelled => shell.borrow_mut().cancel_written_date_calendar(),
        AppNews::WrittenDaySet(day) => shell.borrow_mut().set_written_day_from_calendar(day),
        AppNews::NoteActionsDialogAnswered(answer) => {
            shell.borrow_mut().answer_note_actions_dialog(&answer);
        }
        AppNews::ToolbarControlPressed(control) => {
            shell.borrow_mut().press_toolbar_control(control);
        }
        AppNews::EditMenuAsked => shell.borrow_mut().ask_for_edit_menu(),
        AppNews::AnyPointer(pointer, time) => shell.borrow_mut().follow_any_pointer(&pointer, time),
        AppNews::StripPanStarted(time) => shell.borrow_mut().start_strip_pan(time),
        AppNews::StripSettled(pane, time) => shell.borrow_mut().settle_strip(pane, time),
        AppNews::SettingsPane(action) => shell.borrow_mut().take_settings_pane_action(action),
    }
    shell
}

fn app_events(shell: &SharedShell, event: &HostEvent) -> Option<AppNews> {
    if is_taken_by_the_app(event) {
        return Some(AppNews::Event(event.clone()));
    }
    shell
        .borrow()
        .action_of_key_off_the_notebook_view(event)
        .map(AppNews::ActionOffTheNotebookView)
}

fn keeps_last_frame(shell: &SharedShell) -> bool {
    shell.borrow().drawn_frame_kept()
}

const WHOLE_AREA: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    placing: Placing::At(Point::new(0.0, 0.0)),
    ..Style::COLUMN
};

const ROOT_VIEW_AND_MAIN_CONTROL: &str = "notebook";

fn root(values: &RootValues) -> View<AppNews> {
    let views = column(vec![
        values.notebook_view.paper_view(),
        values.notebook_view.scroll_around_the_notebook_view(),
        values.notebook_view.view_at_root(),
        values.new_note_control.view_at_root(),
        shown_when(
            values.strip.holds_sidebars,
            "strip",
            sidebar_views::strip_props(values),
            |props| sidebar_views::strip_panes(&props),
        )
        .style(WHOLE_AREA),
        shown_when(
            values.sidebars_beside,
            "side panels",
            sidebar_views::side_panels_props(values),
            |props| sidebar_views::beside_panels(&props),
        )
        .style(WHOLE_AREA),
        component("toolbar views", values.toolbar.props(), toolbar_views).style(WHOLE_AREA),
        values.covered_top.view(),
    ])
    .named(ROOT_VIEW_AND_MAIN_CONTROL)
    .on_any_pointer(AppNews::AnyPointer)
    .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        ..Style::COLUMN
    });
    let views = values.spelling_menu.menu_over(views).overlay_of_views(
        values.interface.settings_pane_open,
        "settings pane overlay",
        values.settings.settings_pane_with_appearance_preview_props(
            values.interface.custom_note_date_format,
            values.notebook_view.shell(),
            values.host,
        ),
        OverlayOfViews {
            set_up: settings_pane_with_appearance_preview,
            close: AppNews::SettingsPane(SettingsPaneAction::Close),
        },
    );
    values.warm_up_dialog.dialog_over(views)
}

/// Notebook, as an app any host can run.
///
/// It is given the storage thread, the library file's path, its launch time and a random seed, as it reads no clock
/// and makes no random numbers. It reads blocks ahead of the scroll and never waits for a read while it scrolls or
/// draws, but at launch, for a save, at close and when a key needs blocks that are not loaded.
///
/// The selection, the typing format, whether the toolbar shows and window focus are in its interface
/// model, which changes only by applying an action: keys, text commands, the toolbar's controls, the new note control,
/// the pull and focus send actions, and the app reads what applying one asks it to read, makes the edits it planned and
/// carries out what it asks of the host.
///
/// Once the notebook view opens it puts the caret at launch: at the end of the viewport anchor's block when no
/// anchor was saved, and otherwise at the start of the first block whose top is in the viewport. A primary press of
/// the mouse moves it, and so do the keys and text commands that name the actions that move the caret or extend the
/// selection, after which the viewport moves as little as it must to show the selection head. The keys for the
/// start and the end of the notebook load the blocks there in place of those loaded and jump the viewport to them,
/// and Select All loads the note the caret is in and selects all of it. Dragging selects, a double or triple click
/// selects a word or a block, Shift with a press extends the selection, and dragging past the viewport scrolls
/// toward the pointer. It draws the caret unless the host does, blinking while the window has the keyboard's focus,
/// and the selection unless the host does. Where the platform runs the selection gestures, the app starts none of
/// its own and takes the selection the platform sets through the text input document; asked what lies under a point,
/// it names the toolbar and list markers controls and the rest of a block text. While an on-screen keyboard covers
/// part of the app area, the viewport moves to keep the caret as far above it as the toolbar reaches below a caret,
/// frame by frame as the keyboard moves, and the notebook view keeps that much room below the last note.
///
/// A list item drags with its child blocks from its list marker: a mouse lifts it by pressing the marker and moving,
/// a finger by holding the marker for 400 ms. A release drops it as one edit; Escape, the platform cancelling the
/// touch or a second finger put it back.
///
/// Once the caret is placed it starts text input, and is its own text input document: the platform's typing replaces
/// the selection through it, and the keys and text commands that split a block and delete edit the blocks too. Each
/// edit is planned into a patch, applied to the open library, and the changed blocks are laid out again. The library
/// records it as an undo step, and Undo and Redo apply a step's patches the same way, reading its note first when its
/// blocks are not loaded and moving the viewport just far enough to show the selection they put back. A format action
/// sets or clears its format over the selection as one undo step, and at a caret changes the typing format, which
/// lasts while typing moves the caret and ends when anything else moves it. After a press, or a selection the
/// platform's gestures make, the toolbar floats beside the selection, until typing, a key that moves the caret or a
/// scroll by the person hides it; it stays still while the person formats, and releasing a press on one of its
/// controls runs that control's action as its key does.
///
/// Copy and cut write the selection to the clipboard as a fragment in the app's own format, with its plain text
/// beside it, and cut deletes the selection as an undo step of its own. Paste asks the host to read the clipboard,
/// and once the reply comes puts the fragment it holds in place of the selection then, in the note at the caret, as
/// one undo step whatever its size.
///
/// The new note action adds a note with one empty body block at the end of the notebook, or goes to the newest note
/// when it is blank, and jumps the viewport so that the note's view starts at the top of the viewport. A library that
/// holds no notebook gets one named "Notebook" once the read at launch finds none, and a notebook with no note gets
/// its first note. Unless the pointer is a finger, the new note control sits at the end of the notebook view, below the
/// last note, in room the notebook view keeps for it; it fades in while the mouse is over that room, and releasing a
/// press on it runs the new note action. With a finger, on a host that owns its scroller, pulling the notebook past
/// its end far enough arms the new note action and letting go runs it; the control shows the pull in the room past
/// the end, and a host that plays haptics is asked for one as the pull arms and disarms.
///
/// The open library saves the unsaved blocks 800 ms after the last edit, through a wake it asks the host for, and
/// at once when the app leaves the screen; when the person asks to close the window it saves and asks the host to
/// close once storage has answered. A save carries the exact note heights and the viewport anchor, and the app
/// waits for its answer; one storage refuses is tried again 5 s later. A close request whose save storage refuses
/// keeps the window open and tries again every 500 ms, closing once a save is taken or 5 s after the request. An input method's composing text is drawn in
/// its block, underlined, and goes into it as one edit and one undo step when the composition ends, which a press, a
/// key the app acts on, leaving the screen or closing makes happen first.
///
/// It lays out at the text size in effect in the current notebook: the notebook's own, else the library's for this
/// device, else the platform's size of body text the host reports. The keys for a larger and a smaller text size step
/// it one pixel within 10 to 32 px, and the key for the default clears it; each changes the notebook's value when it
/// holds one and the library's otherwise. A different size lays out every block again and keeps the caret's block
/// where it is on screen when the caret is in view, and the viewport anchor otherwise. The size is saved like an
/// edit.
///
/// The host's question of where to open the window is answered with the place saved in the library file, and the place
/// the host reports is saved with the next save.
///
/// It runs on the kit's app (`docs/design/components.md`), whose root holds its views and the notebook view's leaf;
/// the model's values are stamped after each event, and news no view takes is an action.
#[derive(Debug)]
pub struct NotebookApp {
    shell: SharedShell,
    kit: KitApp<SharedShell, RootValues, AppNews>,
}

impl NotebookApp {
    /// The views whose drawing ran for the last frame, in tree order, by name.
    #[must_use]
    pub fn drawn_again(&self) -> &[String] {
        self.kit.drawn_again()
    }

    /// An app that opens the library file at `library_path` through `storage`, launched at `launch_time`, making
    /// the random part of new ids from `random_seed`.
    ///
    /// It asks storage to open the file at once, without waiting, so the file opens while the host opens its window.
    #[must_use]
    pub fn new(
        storage: Storage,
        library_path: PathBuf,
        launch_time: Time,
        random_seed: u64,
    ) -> Self {
        let shell = Rc::new(RefCell::new(NotebookShell::new(
            storage,
            library_path,
            launch_time,
            random_seed,
        )));
        let kit = KitApp::new(KitParts {
            model: Rc::clone(&shell),
            make_values,
            stamp_values: stamping::stamp_values,
            root,
            apply,
            other_events: app_events,
            keeps_last_frame,
        });
        Self { shell, kit }
    }

    fn shell(&self) -> Ref<'_, NotebookShell> {
        self.shell.borrow()
    }

    fn changed(self, change: impl FnOnce(&mut NotebookShell)) -> Self {
        change(&mut self.shell.borrow_mut());
        self
    }
}

impl App for NotebookApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        if self.a_dialog_keeps_the_settings_pane_as_it_is(&event) {
            return EventOutcome::Ignored;
        }
        let event = self
            .shell()
            .key_in_place_of_menu_bar_choice(&event, || {
                self.kit.focused_field_selection().is_some()
            })
            .or_else(|| {
                self.shell()
                    .choice_in_place_of_key_over_settings_pane(&event)
            })
            .unwrap_or(event);
        self.shell.borrow_mut().drop_suggestions_awaited_at(&event);
        let time = event.time;
        let outcome = self.kit.handle_event(self.in_the_mode_in_effect(event));
        let changed_mode = self.shell().state_in_changed_mode();
        if let Some(state) = changed_mode {
            self.kit.handle_event(HostEvent {
                time,
                kind: HostEventKind::StateChanged(state),
            });
        }
        outcome
    }

    fn warm_up_display_list(&mut self, number: usize) -> Option<::drawing::DisplayList> {
        self.kit.warm_up_display_list(
            |shell| {
                let view = shell.borrow_mut().set_up_warm_up_view(number)?;
                Some((view.time, view))
            },
            |shell, view, display_list| shell.borrow_mut().finish_warm_up_view(view, display_list),
        )
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        self.kit.draw_frame(request)
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.kit.text_input()
    }

    fn text_input_at(&mut self, now: HostTime) -> Option<&mut dyn TextInputDocument> {
        self.shell.borrow_mut().note_event_time(now);
        self.kit.text_input()
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        self.kit.hit_kind(point)
    }

    fn is_bare_paper(&self, point: Point) -> bool {
        self.kit.is_bare_paper(point)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.shell
            .borrow_mut()
            .follow_text_field_for_menu_bar(|| self.kit.focused_field_selection());
        self.kit.drain_requests(requests);
    }

    fn window_place_at_open(&mut self) -> Option<WindowPlace> {
        self.shell.borrow_mut().window_place_at_open()
    }

    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        self.kit.wake_from_threads_with(waker.clone());
        self.shell.borrow_mut().wake_from_threads_with(waker);
    }
}

impl DescribesControls for NotebookApp {
    fn control_descriptions(&self) -> ControlDescriptions {
        self.kit.control_descriptions()
    }
}
