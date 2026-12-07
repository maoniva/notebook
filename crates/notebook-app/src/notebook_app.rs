use std::cell::{Ref, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use geometry::{Point, Rect};
use host_contract::{
    App, Composition, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostRequest, HostTime,
    InputOffset, InputRange, InputSelection, RangeRect, TextDirection, TextInputDocument, TextUnit,
    ThreadWaker, WindowPlace, WritingDirection,
};
use interface_kit::{
    ControlDescriptions, DescribesControls, FieldEnd, KitApp, KitParts, Length, Pane, PanesPlace,
    Placing, RowGlide, RowReveal, SidePanelsPlace, Style, View, WrappedShared, column, component,
    panes, panes_place, shown_when, side_panels, wrapped,
};
use notebook_info_sidebar::{HeaderNote, InfoSidebarLook, InfoSidebarProps, info_sidebar};
use notebook_model::{NoteId, Time};
use notebook_notes_sidebar::{
    NoteListLook, NoteListProps, NoteRow, NoteRowPress, NotesFound, NotesSidebarLook,
    NotesSidebarProps, SwitcherLook, notes_sidebar,
};
use notebook_store::Storage;
use reactive_values::{Reactive, Readable, Worker, worker_on};

use crate::interface_values::{InterfaceValues, make_interface_values, stamp_interface_values};
use crate::shell::{
    NotebookShell, Screen, SearchAsked, SearchRequestWaiting, WrappedScreen, ask_for_search,
    is_app_event,
};

mod readers;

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
    sidebars_on_strip: Reactive<bool>,
    sidebars_beside: Reactive<bool>,
    side_panels_place: Reactive<SidePanelsPlace>,
    shell: WrappedShared<NotebookShell>,
}

#[derive(Clone, Debug)]
enum AppNews {
    Event(HostEvent),
    NewNoteInHeader,
    NoteOrderInHeader,
    NotebookSwitcherPressed,
    NoteRowPressed(NoteRowPress),
    SearchEdited(String),
    SearchFinished(FieldEnd),
    DatesPressed,
    NoteActionsPressed(NoteId),
}

fn make_search(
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

fn make_values(shell: &SharedShell) -> RootValues {
    let note_list_offset = shell.borrow_mut().keep_note_list_offset();
    let interface = make_interface_values(shell.borrow().interface_model());
    let search_asked_again =
        Reactive::new("search asked again", shell.borrow().search_asked_again());
    let waiting = SearchRequestWaiting::default();
    let notes_found = make_search(&interface, search_asked_again, &waiting);
    shell.borrow_mut().keep_search(notes_found, waiting);
    let strip_place = panes_place("strip shift");
    shell.borrow_mut().keep_strip_place(strip_place);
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
            shell.borrow().info_sidebar_notes(),
        ),
        strip_place,
        sidebars_on_strip: Reactive::new("sidebars on strip", shell.borrow().sidebars_on_strip()),
        sidebars_beside: Reactive::new("sidebars beside", shell.borrow().sidebars_beside()),
        side_panels_place: Reactive::new("side panels place", shell.borrow().side_panels_place()),
        shell: WrappedShared::new("notebook shell", Rc::clone(shell)),
    }
}

fn stamp_values(shell: &SharedShell, values: &RootValues) {
    stamp_shell_values(&shell.borrow(), values);
    values.notes_found.with(|_| ());
    shell.borrow_mut().send_search_asked();
}

fn stamp_shell_values(shell: &NotebookShell, values: &RootValues) {
    stamp_interface_values(shell.interface_model(), &values.interface);
    values.search_asked_again.set(shell.search_asked_again());
    values.notes_sidebar.set(shell.notes_sidebar_look());
    values.notebook_switcher.set(shell.notebook_switcher_look());
    values.note_list.set(shell.note_list_look());
    if values.note_rows_revision.get() != shell.note_rows_revision() {
        values.note_rows_revision.set(shell.note_rows_revision());
        values.note_rows.set(shell.note_rows());
    }
    values.marked_note_row.set(shell.marked_note_row());
    values.revealed_note_row.set(shell.revealed_note_row());
    values.glided_note_row.set(shell.glided_note_row());
    values.info_sidebar_look.set(shell.info_sidebar_look());
    values.info_sidebar_notes.set(shell.info_sidebar_notes());
    values.sidebars_on_strip.set(shell.sidebars_on_strip());
    values.sidebars_beside.set(shell.sidebars_beside());
    values.side_panels_place.set(shell.side_panels_place());
}

fn apply(shell: SharedShell, action: AppNews) -> SharedShell {
    match action {
        AppNews::Event(event) => {
            let _ = shell.borrow_mut().take_app_event(&event);
        }
        AppNews::NewNoteInHeader => shell.borrow_mut().press_new_note_in_header(),
        AppNews::NoteOrderInHeader => shell.borrow_mut().press_note_order_in_header(),
        AppNews::NotebookSwitcherPressed => shell.borrow_mut().press_notebook_switcher(),
        AppNews::NoteRowPressed(press) => shell.borrow_mut().press_note_row(press),
        AppNews::SearchEdited(text) => shell.borrow_mut().edit_search(text),
        AppNews::SearchFinished(end) => shell.borrow_mut().finish_search(end),
        AppNews::DatesPressed => shell.borrow_mut().press_dates(),
        AppNews::NoteActionsPressed(note) => shell.borrow_mut().press_note_actions(note),
    }
    shell
}

fn app_events(_: &SharedShell, event: &HostEvent) -> Option<AppNews> {
    is_app_event(event).then(|| AppNews::Event(event.clone()))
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

#[derive(Clone, Copy)]
struct ScreenProps {
    screen: Screen,
    shell: WrappedShared<NotebookShell>,
}

fn wrapped_screen(props: ScreenProps) -> View<AppNews> {
    let ScreenProps { screen, shell } = props;
    wrapped(screen.name(), WrappedScreen::new(screen, shell.get())).style(WHOLE_AREA)
}

fn screen(screen: Screen, shell: WrappedShared<NotebookShell>) -> View<AppNews> {
    let props = ScreenProps { screen, shell };
    component(screen.name(), props, wrapped_screen)
}

#[derive(Clone, Copy)]
struct SidebarViewsProps {
    notes: NotesSidebarProps<AppNews>,
    info: InfoSidebarProps<AppNews>,
    strip_place: PanesPlace,
    side_panels_place: Reactive<SidePanelsPlace>,
}

fn sidebar_views_props(values: &RootValues) -> SidebarViewsProps {
    SidebarViewsProps {
        notes: NotesSidebarProps {
            look: values.notes_sidebar,
            new_note: || AppNews::NewNoteInHeader,
            note_order: || AppNews::NoteOrderInHeader,
            search_text: values.interface.search_text,
            search_edited: AppNews::SearchEdited,
            search_finished: AppNews::SearchFinished,
            switcher: values.notebook_switcher,
            switcher_pressed: || AppNews::NotebookSwitcherPressed,
            note_list: NoteListProps {
                look: values.note_list,
                rows: values.note_rows,
                found: values.notes_found,
                marked: values.marked_note_row,
                revealed: values.revealed_note_row,
                glided: values.glided_note_row,
                offset: values.note_list_offset,
                row_pressed: |row| AppNews::NoteRowPressed(NoteRowPress::Row(row)),
                row_menu: |row, at| AppNews::NoteRowPressed(NoteRowPress::Menu { row, at }),
                row_swiped: |row| AppNews::NoteRowPressed(NoteRowPress::Swiped(row)),
                row_action: |row, action| {
                    AppNews::NoteRowPressed(NoteRowPress::Action { row, action })
                },
            },
        },
        info: InfoSidebarProps {
            look: values.info_sidebar_look,
            notes: values.info_sidebar_notes,
            dates_pressed: || AppNews::DatesPressed,
            note_actions_pressed: AppNews::NoteActionsPressed,
        },
        strip_place: values.strip_place,
        side_panels_place: values.side_panels_place,
    }
}

fn notes_sidebar_views(props: SidebarViewsProps) -> View<AppNews> {
    component("notes sidebar", props.notes, notes_sidebar).named("notes sidebar views")
}

fn info_sidebar_views(props: SidebarViewsProps) -> View<AppNews> {
    component("info sidebar", props.info, info_sidebar).named("info sidebar views")
}

fn strip_panes(props: SidebarViewsProps) -> View<AppNews> {
    let [notes_share, notebook_share, info_share] = crate::shell::STRIP_SHARES;
    panes(
        props.strip_place,
        vec![
            Pane {
                name: "notes pane",
                share: notes_share,
                view: notes_sidebar_views(props),
            },
            Pane {
                name: "notebook pane",
                share: notebook_share,
                view: column(Vec::new()),
            },
            Pane {
                name: "info pane",
                share: info_share,
                view: info_sidebar_views(props),
            },
        ],
    )
}

fn beside_panels(props: SidebarViewsProps) -> View<AppNews> {
    side_panels(
        props.side_panels_place,
        notes_sidebar_views(props),
        column(Vec::new()),
        info_sidebar_views(props),
    )
}

fn root(values: &RootValues) -> View<AppNews> {
    column(vec![
        screen(Screen::NotebookView, values.shell),
        screen(Screen::Sidebars, values.shell).draws_over_selection(),
        shown_when(
            values.sidebars_on_strip,
            "strip",
            sidebar_views_props(values),
            strip_panes,
        )
        .style(WHOLE_AREA),
        shown_when(
            values.sidebars_beside,
            "side panels",
            sidebar_views_props(values),
            beside_panels,
        )
        .style(WHOLE_AREA),
        screen(Screen::Toolbar, values.shell),
        screen(Screen::KeyboardFocus, values.shell),
        screen(Screen::Menus, values.shell),
        screen(Screen::Dialogs, values.shell),
        screen(Screen::CoveredTop, values.shell),
    ])
    .named("notebook")
    .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        ..Style::COLUMN
    })
}

/// Notebook, as an app any host can run.
///
/// It is given the storage thread and the path of the library file when it is made, the time it launched and a random
/// seed, since it reads no clock and makes no random numbers of its own: a block an edit makes takes its id from the
/// launch time plus the host's time since it started, and from numbers made from the seed. It reads at launch once the host has started and reported the app area's
/// size, and from then on reads blocks ahead of the scroll, further ahead the faster it goes. It never waits for a
/// read while it scrolls or draws a frame: the storage thread wakes it through the host when a reply is ready, it
/// lays out at most a frame's amount of the blocks that came in each frame, nearest the viewport first, and where
/// blocks are not in yet a frame draws the paper of their notes. It waits for storage only at launch, for a save, at
/// close, and when a key needs blocks that are not loaded.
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
/// It runs on the kit's app (`docs/design/components.md`): each of today's screens is one wrapped control under the
/// root, in the order they are drawn, each set up as a component in a scope of its own, and the kit routes their
/// input, the topmost first, places them, draws them and gathers their descriptions. The interface model's fields are
/// reactive values made in the root's scope and stamped after each event. News about the app that no screen takes is
/// applied as an action.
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
            stamp_values,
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
        self.shell.borrow_mut().note_text_input_time(now);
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
