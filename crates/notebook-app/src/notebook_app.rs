use std::cell::{Ref, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use geometry::{Point, Rect};
use host_contract::{
    App, Composition, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostRequest, HostTime,
    InputOffset, InputRange, InputSelection, PointerEvent, RangeRect, TextDirection,
    TextInputDocument, TextUnit, ThreadWaker, WindowPlace, WritingDirection,
};
use interface_kit::{
    CalendarDay, ControlDescriptions, DescribesControls, DialogAnswer, FieldEnd, KitApp, KitParts,
    Length, PanesPlace, Placing, RowGlide, RowReveal, SidePanelsPlace, Style, View, column,
    component, current_event_time, panes_place, shown_when,
};
use notebook_info_sidebar::{HeaderNote, InfoSidebarLook, NoteActionsItem};
use notebook_model::{NoteId, Time};
use notebook_notes_sidebar::{
    NoteListLook, NoteRow, NoteRowPress, NotesFound, NotesSidebarLook, NotesSidebarMenuItem,
    SwitcherLook,
};
use notebook_store::Storage;
use notebook_toolbar::toolbar_views;
use reactive_values::{Reactive, Worker};

use crate::interface_values::{InterfaceValues, make_interface_values};
use crate::shell::{NotebookShell, SearchRequestWaiting, is_taken_by_the_app};
use sidebar_chrome::SidebarChromeValues;
use toolbar_values::ToolbarValues;

mod chrome_values;
mod new_note_control_view;
mod notebook_view_leaf;
mod readers;
mod sidebar_chrome;
mod sidebar_views;
mod stamping;
mod toolbar_values;

type SharedShell = Rc<RefCell<NotebookShell>>;

#[derive(Clone, Copy, Debug)]
struct RootValues {
    interface: InterfaceValues,
    notes_sidebar: Reactive<NotesSidebarLook>,
    notebook_switcher: Reactive<SwitcherLook>,
    note_list: Reactive<NoteListLook>,
    note_rows: Reactive<Vec<NoteRow>>,
    note_rows_revision: Reactive<u64>,
    marked_note_row: Reactive<Option<u64>>,
    revealed_note_row: Reactive<Option<RowReveal>>,
    glided_note_row: Reactive<Option<RowGlide>>,
    note_list_offset: Reactive<f64>,
    search_asked_again: Reactive<u64>,
    notes_found: Worker<NotesFound>,
    info_sidebar_look: Reactive<InfoSidebarLook>,
    info_sidebar_notes: Reactive<Vec<HeaderNote>>,
    strip_place: PanesPlace,
    strip_pan_may_start: Reactive<bool>,
    sidebars_on_strip: Reactive<bool>,
    sidebars_beside: Reactive<bool>,
    side_panels_place: Reactive<SidePanelsPlace>,
    sidebar_chrome: SidebarChromeValues,
    toolbar: ToolbarValues,
    notebook_view: notebook_view_leaf::NotebookViewValues,
    chrome: chrome_values::ChromeValues,
    new_note_control: new_note_control_view::NewNoteControlValues,
}

#[derive(Clone, Debug)]
enum AppNews {
    Event(HostEvent),
    ActionOffTheNotebookView(notebook_editor::NamedAction),
    NewNoteInHeader,
    NoteOrderInHeader,
    NotebookSwitcherPressed,
    SidebarButtonPressed(notebook_editor::Sidebar),
    SidebarEdgePointer(notebook_editor::Sidebar, PointerEvent, HostTime),
    DesktopSidebarFollowsPointer,
    ControlUsedByKey(crate::shell::ControlUsedByKey),
    NoteRowPressed(NoteRowPress),
    NotesSidebarMenuChose(NotesSidebarMenuItem),
    NotesSidebarMenuClosed,
    NotesSidebarDialogAnswered(DialogAnswer),
    SearchEdited(String),
    SearchFinished(FieldEnd),
    DatesPressed,
    NoteActionsPressed(NoteId),
    NoteActionChose(NoteActionsItem),
    NoteActionsClosed,
    WrittenDateCancelled,
    WrittenDaySet(CalendarDay),
    NoteActionsDialogAnswered(DialogAnswer),
    ToolbarPointer(PointerEvent, HostTime),
    AnyPointer(PointerEvent, HostTime),
    StripPanStarted(HostTime),
    StripSettled(usize, HostTime),
}

fn make_values(shell: &SharedShell) -> RootValues {
    let note_list_offset = shell.borrow_mut().keep_note_list_offset();
    let interface = make_interface_values(shell.borrow().interface_model());
    let search_asked_again =
        Reactive::new("search asked again", shell.borrow().search_asked_again());
    let waiting = SearchRequestWaiting::default();
    let notes_found = sidebar_views::make_search(&interface, search_asked_again, &waiting);
    shell.borrow_mut().keep_search(notes_found, waiting);
    let strip_place = panes_place("strip shift");
    shell.borrow_mut().keep_strip_place(strip_place);
    let toolbar = ToolbarValues::of(shell);
    RootValues {
        interface,
        notes_sidebar: Reactive::new("notes sidebar look", shell.borrow().notes_sidebar_look()),
        notebook_switcher: Reactive::new(
            "notebook switcher look",
            shell.borrow().notebook_switcher_look(),
        ),
        note_list: Reactive::new("note list look", shell.borrow().note_list_look()),
        note_rows: Reactive::new("note rows", shell.borrow().note_rows()),
        note_rows_revision: Reactive::new(
            "note rows revision",
            shell.borrow().note_rows_revision(),
        ),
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
        strip_place,
        strip_pan_may_start: Reactive::new(
            "strip pan may start",
            shell.borrow().strip_pan_may_start(),
        ),
        sidebars_on_strip: Reactive::new("sidebars on strip", shell.borrow().sidebars_on_strip()),
        sidebars_beside: Reactive::new("sidebars beside", shell.borrow().sidebars_beside()),
        side_panels_place: Reactive::new("side panels place", shell.borrow().side_panels_place()),
        sidebar_chrome: SidebarChromeValues::of(&shell.borrow()),
        toolbar,
        notebook_view: notebook_view_leaf::NotebookViewValues::of(shell),
        chrome: chrome_values::ChromeValues::of(&shell.borrow()),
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
        AppNews::NoteOrderInHeader => shell.borrow_mut().press_note_order_in_header(),
        AppNews::NotebookSwitcherPressed => shell.borrow_mut().press_notebook_switcher(),
        AppNews::SidebarButtonPressed(sidebar) => shell.borrow_mut().press_sidebar_button(sidebar),
        AppNews::SidebarEdgePointer(sidebar, pointer, time) => {
            shell
                .borrow_mut()
                .take_sidebar_edge_pointer(sidebar, &pointer, time);
        }
        AppNews::DesktopSidebarFollowsPointer => {}
        AppNews::ControlUsedByKey(control) => shell.borrow_mut().use_control_by_key(control),
        AppNews::NoteRowPressed(press) => shell.borrow_mut().press_note_row(press),
        AppNews::NotesSidebarMenuChose(item) => {
            shell.borrow_mut().choose_in_notes_sidebar_menu(item);
        }
        AppNews::NotesSidebarMenuClosed => shell.borrow_mut().forget_notes_sidebar_menus(),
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
        AppNews::ToolbarPointer(pointer, time) => {
            shell.borrow_mut().take_toolbar_pointer(&pointer, time);
        }
        AppNews::AnyPointer(pointer, time) => shell.borrow_mut().follow_any_pointer(&pointer, time),
        AppNews::StripPanStarted(time) => shell.borrow_mut().start_strip_pan(time),
        AppNews::StripSettled(pane, time) => shell.borrow_mut().settle_strip(pane, time),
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
    column(vec![
        values.notebook_view.paper_view(),
        values.notebook_view.scroll_around_the_notebook_view(),
        values.notebook_view.view_at_root(),
        values.new_note_control.view(),
        shown_when(
            values.sidebars_on_strip,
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
        component("toolbar", values.toolbar.props(), toolbar_views).style(WHOLE_AREA),
        values.chrome.covered_top_view(),
    ])
    .named(ROOT_VIEW_AND_MAIN_CONTROL)
    .on_any_pointer(AppNews::AnyPointer)
    .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        ..Style::COLUMN
    })
}

/// The stamps of the last changes of the model's composition and search text and of the info sidebar's notes and
/// look, each from its reactive value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeptValuesChangedAt {
    /// The stamp of the model's `composition`.
    pub composition: u64,
    /// The stamp of the model's `search_text`.
    pub search_text: u64,
    /// The stamp of the info sidebar's notes.
    pub info_sidebar_notes: u64,
    /// The stamp of the info sidebar's look.
    pub info_sidebar_look: u64,
}

/// Notebook, as an app any host can run.
///
/// It is given the storage thread, the library file's path, its launch time and a random seed, as it reads no clock
/// and makes no random numbers. It reads blocks ahead of the scroll and never waits for a read while it scrolls or
/// draws, but at launch, for a save, at close and when a key needs blocks that are not loaded.
///
/// The selection, the typing format, whether the toolbar shows, the text size and window focus are its interface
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
/// It lays out at the text size the library file holds for this device, read while the host opens its window, or
/// at 13 px when none is saved. The keys for a larger, a smaller and the default text size step through the sizes
/// from 11 to 24 px, lay out every block again, and keep the caret's block where it is on screen when the caret is in
/// view, and the viewport anchor otherwise. The size is saved like an edit.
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

    /// The stamps of the last changes of the values stamped from fields the app keeps that are not `Copy`.
    #[must_use]
    pub fn kept_values_changed_at(&self) -> KeptValuesChangedAt {
        let values = self.kit.values();
        KeptValuesChangedAt {
            composition: values.interface.composition.changed_at(),
            search_text: values.interface.search_text.changed_at(),
            info_sidebar_notes: values.info_sidebar_notes.changed_at(),
            info_sidebar_look: values.info_sidebar_look.changed_at(),
        }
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
        self.kit.handle_event(event)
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

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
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

impl TextInputDocument for NotebookApp {
    fn text_len(&self) -> InputOffset {
        self.shell().text_len()
    }

    fn text_in_range(&self, range: InputRange) -> String {
        self.shell().text_in_range(range)
    }

    fn selection(&self) -> InputSelection {
        TextInputDocument::selection(&*self.shell())
    }

    fn composing_range(&self) -> Option<InputRange> {
        self.shell().composing_range()
    }

    fn line_rects(&self, range: InputRange) -> Vec<RangeRect> {
        self.shell().line_rects(range)
    }

    fn character_rects(&self, range: InputRange) -> Vec<RangeRect> {
        self.shell().character_rects(range)
    }

    fn caret_rect(&self, offset: InputOffset) -> Rect {
        self.shell().caret_rect(offset)
    }

    fn offset_at_point(&self, point: Point) -> InputOffset {
        self.shell().offset_at_point(point)
    }

    fn unit_boundary(
        &self,
        offset: InputOffset,
        unit: TextUnit,
        direction: TextDirection,
    ) -> Option<InputOffset> {
        self.shell().unit_boundary(offset, unit, direction)
    }

    fn writing_direction(&self, offset: InputOffset) -> WritingDirection {
        self.shell().writing_direction(offset)
    }

    fn replace_range(&mut self, range: InputRange, text: &str) {
        self.shell.borrow_mut().replace_range(range, text);
    }

    fn set_composing(&mut self, composition: Composition) {
        self.shell.borrow_mut().set_composing(composition);
    }

    fn end_composing(&mut self) {
        self.shell.borrow_mut().end_composing();
    }

    fn set_selection(&mut self, selection: InputSelection) {
        self.shell.borrow_mut().set_selection(selection);
    }
}

impl DescribesControls for NotebookApp {
    fn control_descriptions(&self) -> ControlDescriptions {
        self.kit.control_descriptions()
    }
}
