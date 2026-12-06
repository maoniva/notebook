use std::cell::{Ref, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use geometry::{Point, Rect, Scaling};
use host_contract::{
    App, Composition, EventOutcome, Frame, FrameRequest, HitKind, HostEvent, HostRequest,
    HostTime, InputOffset, InputRange, InputSelection, RangeRect, TextDirection,
    TextInputDocument, TextUnit, ThreadWaker, WindowPlace, WritingDirection,
};
use interface_kit::{
    ControlDescriptions, DescribesControls, KitApp, KitParts, Length, Placing,
    Style, View, WrappedShared, column, component, wrapped,
};
use notebook_editor::{ChromeRegion, InterfaceModel, OpenSidebars};
use notebook_model::{BlockId, Selection, Time};
use notebook_sync_contract::{SyncEngine, SyncStatus};
use notebook_store::{NoteSummary, Storage};
use notebook_view::{PlacedBlock, ViewportAnchor};

use crate::interface_values::{InterfaceValues, make_interface_values, stamp_interface_values};
use crate::key_store_services::KeyStoreServices;
use crate::shell::{DrawnToolbarControl, NotebookShell, Screen, WrappedScreen, is_app_event};

type SharedShell = Rc<RefCell<NotebookShell>>;

/// The values the root is set up with: the interface model's reactive values, and the shell the wrapped screens share.
#[derive(Clone, Copy, Debug)]
struct RootValues {
    interface: InterfaceValues,
    shell: WrappedShared<NotebookShell>,
}

/// What the kit's app hands Notebook to apply: news about the app that no screen takes, such as a start, a change of
/// the host's state, a wake, or storage's and sync's wake of the interface thread.
#[derive(Clone, Debug)]
enum NotebookAction {
    AppEvent(HostEvent),
}

fn make_values(shell: &SharedShell) -> RootValues {
    RootValues {
        interface: make_interface_values(shell.borrow().interface_model()),
        shell: WrappedShared::new("notebook shell", Rc::clone(shell)),
    }
}

fn stamp_values(shell: &SharedShell, values: RootValues) {
    stamp_interface_values(shell.borrow().interface_model(), values.interface);
}

fn apply(shell: SharedShell, action: NotebookAction) -> SharedShell {
    match action {
        NotebookAction::AppEvent(event) => {
            let _ = shell.borrow_mut().take_app_event(event);
        }
    }
    shell
}

fn app_events(_: &SharedShell, event: &HostEvent) -> Option<NotebookAction> {
    is_app_event(event).then(|| NotebookAction::AppEvent(event.clone()))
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

fn wrapped_screen((screen, shell): (Screen, WrappedShared<NotebookShell>)) -> View<NotebookAction> {
    wrapped(screen.name(), WrappedScreen::new(screen, shell.get())).style(WHOLE_AREA)
}

fn screen(screen: Screen, values: RootValues) -> View<NotebookAction> {
    component(screen.name(), (screen, values.shell), wrapped_screen)
}

fn root(values: RootValues) -> View<NotebookAction> {
    column(vec![
        screen(Screen::NotebookView, values),
        screen(Screen::Sidebars, values).draws_over_selection(),
        screen(Screen::Toolbar, values),
        screen(Screen::KeyboardFocus, values),
        screen(Screen::Menus, values),
        screen(Screen::Dialogs, values),
        screen(Screen::CoveredTop, values),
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
    kit: KitApp<SharedShell, RootValues, NotebookAction>,
}

impl NotebookApp {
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

    /// The selection, or `None` until the notebook view opens with a block to put the caret in.
    ///
    /// A frame shows a caret as a fill, so this is how a script sees which text position it is at.
    #[must_use]
    pub fn selection(&self) -> Option<Selection> {
        self.shell().selection()
    }

    /// The caret's rectangle in the last frame, in the app area, or `None` when it drew no caret.
    ///
    /// A frame holds the caret as one fill among many, so this is how a script sees where it was drawn.
    #[must_use]
    pub fn drawn_caret(&self) -> Option<Rect> {
        self.shell().drawn_caret()
    }

    /// The rectangles the last frame filled behind the text the selection covers, in the order it drew them.
    ///
    /// A host sees the frame's pixels but not which of them are the selection, so this is how a script sees where
    /// it was drawn.
    #[must_use]
    pub fn selection_rects_drawn(&self) -> Vec<Rect> {
        self.shell().selection_rects_drawn().to_vec()
    }

    /// How opaque the chrome region is drawn now, from 0 to 1, or `None` where the host's pointer is a finger, whose
    /// chrome never fades.
    ///
    /// A frame draws a faded region as one picture, so this is how a script sees how far a fade has gone.
    #[must_use]
    pub fn chrome_opacity(&self, region: ChromeRegion) -> Option<f32> {
        self.shell().chrome_opacity(region)
    }

    /// The selection of the open dialog's text field while it has the focus, in UTF-8 bytes of its text.
    #[must_use]
    pub fn dialog_field_selection(&self) -> Option<InputSelection> {
        self.shell().dialog_field_selection()
    }

    /// How far scrolling had moved the viewport through the notebook when the last frame was drawn, towards the end
    /// when positive, as [`NotebookView::scrolled_distance`] counts it.
    ///
    /// Keeping the viewport anchor changes the viewport offset without moving what is on screen, so this is how a
    /// script tells a scroll from drift between two frames.
    #[must_use]
    pub fn drawn_scrolled_distance(&self) -> i64 {
        self.shell().drawn_scrolled_distance()
    }

    /// The viewport offset when the last frame was drawn, or 0 when it was drawn with no notebook view.
    ///
    /// A frame kept while a far place is brought in shows the viewport where it was, so this is how a script finds
    /// the block tops a frame drew from where it drew the blocks.
    #[must_use]
    pub fn drawn_viewport_offset(&self) -> u64 {
        self.shell().drawn_viewport_offset()
    }

    /// Where the text of `block` sits from the block's top left corner: right by its indent and list marker, down by
    /// the space above it; `None` when the block is not laid out.
    ///
    /// A frame draws a block's glyphs from that point, so this is how a script finds a block's top from its glyphs.
    #[must_use]
    pub fn block_text_offset(&self, block: BlockId) -> Option<Point> {
        self.shell().block_text_offset(block)
    }

    /// The interface model: the selection, the typing format, composing text, whether the toolbar shows, the
    /// dragged list item, the text size and window focus.
    ///
    /// The model is drawn but not shown whole, so this is how a test sees that drawing leaves it as it was.
    #[must_use]
    pub fn interface_model(&self) -> InterfaceModel {
        self.shell().interface_model().clone()
    }

    /// The toolbar the last frame drew shown, taking presses, with where it was and each control of its row, from the
    /// leading end, or `None` when it drew none or drew it fading out.
    ///
    /// A frame holds the toolbar as shapes and glyphs, so this is how a script sees where it floated and what its
    /// controls showed.
    #[must_use]
    pub fn drawn_toolbar(&self) -> Option<(Rect, Vec<DrawnToolbarControl>)> {
        self.shell().drawn_toolbar()
    }

    /// Where the last frame drew the raised fill of the toolbar's chosen heading, as it slides from one segment to
    /// another, or `None` when it drew no toolbar or no heading is chosen.
    ///
    /// A frame holds the fill as one rounded rectangle among many, so this is how a script sees it slide.
    #[must_use]
    pub fn drawn_chosen_heading(&self) -> Option<Rect> {
        self.shell().drawn_chosen_heading()
    }

    /// How opaque the last frame drew the toolbar, from 0 for not drawn to 255 for drawn whole, as it fades in and out.
    ///
    /// A frame holds the fading toolbar as one faded picture, so this is how a script sees how far it has faded.
    #[must_use]
    pub fn drawn_toolbar_opacity(&self) -> u8 {
        self.shell().drawn_toolbar_opacity()
    }

    /// How the last frame scaled the toolbar as it grew in or shrank away: about which point, and by how much, 1
    /// when it drew it at its whole size.
    ///
    /// A frame holds the growing toolbar as one scaled picture, so this is how a script sees how far it has grown.
    #[must_use]
    pub fn drawn_toolbar_scaling(&self) -> Scaling {
        self.shell().drawn_toolbar_scaling()
    }

    /// The controls the last frame drew, the toolbar's and the new note control, each by the name of its action,
    /// with where it is.
    ///
    /// A frame holds the controls as shapes and glyphs, so this is how a script finds a control to press.
    #[must_use]
    pub fn drawn_controls(&self) -> Vec<(&'static str, Rect)> {
        self.shell().drawn_controls()
    }

    /// Whether the last frame drawn was the one before it, kept as it was while the blocks of a far place were
    /// brought in (ADR 0013).
    ///
    /// A kept frame looks like any other, so this is how a program measuring scrolling tells it apart.
    #[must_use]
    pub fn drawn_frame_kept(&self) -> bool {
        self.shell().drawn_frame_kept()
    }

    /// Where the frame drew the list item lifted by a list drag, as the top left corner of its first block in the app
    /// area, or `None` when no list item is lifted.
    ///
    /// A frame holds the lifted blocks as glyphs, so this is how a script sees where the lifted item is drawn.
    #[must_use]
    pub fn lifted_item_drawn_at(&self) -> Option<Point> {
        self.shell().lifted_item_drawn_at()
    }

    /// Where the last frame drew each block it drew, as its top left corner in the app area, in notebook order.
    ///
    /// A list drag draws blocks away from their block tops, so this is how a script sees where they were drawn.
    #[must_use]
    pub fn blocks_drawn_at(&self) -> Vec<(BlockId, Point)> {
        self.shell().blocks_drawn_at().to_vec()
    }

    /// The name of the open notebook, or `None` until the read at launch is taken in.
    ///
    /// A host sees no notebook's name, so this is how a script sees the name an empty library's first notebook got.
    #[must_use]
    pub fn notebook_name(&self) -> Option<String> {
        self.shell().notebook_name().map(str::to_owned)
    }

    /// The height of the notebook view, or `None` until it is open: every note view and note separator, and the
    /// room kept below the last note for an on-screen keyboard. The new note control adds nothing to it.
    ///
    /// A host sees the frames but not the geometry of the notebook view, so this is how a script sees what room is
    /// kept.
    #[must_use]
    pub fn notebook_height(&self) -> Option<u64> {
        self.shell().notebook_height()
    }

    /// The note list's scrolled place, or `None` while the notes sidebar shows none of it.
    ///
    /// A host sees the note list's scroller only where it owns its scrollers, so this is how a script reads it
    /// elsewhere.
    #[must_use]
    pub fn note_list_offset(&self) -> Option<f64> {
        self.shell().note_list_offset()
    }

    /// How far past an end of the notebook view the last frame was drawn while the host's scroller bounced there, in
    /// whole pixels: below the end when positive, above the start when negative, and 0 otherwise.
    ///
    /// The viewport offset stops at either end, so this is how a script sees the notes drawn moving with a bounce.
    #[must_use]
    pub fn drawn_bounce(&self) -> i32 {
        self.shell().drawn_bounce()
    }

    /// The notes of the open notebook, in notebook order as edits leave them, or none until the read at launch is
    /// taken in.
    ///
    /// A host sees no note's summary, so this is how a script sees which notes an edit removed and when a note was
    /// last modified.
    #[must_use]
    pub fn notes(&self) -> Vec<NoteSummary> {
        self.shell().notes().to_vec()
    }

    /// The viewport anchor, or `None` until the notebook view is open with a block laid out.
    ///
    /// A host sees the frames but not which block the viewport keeps still, so this is how a script sees the
    /// viewport anchor a save carries.
    #[must_use]
    pub fn viewport_anchor(&self) -> Option<ViewportAnchor> {
        self.shell().viewport_anchor()
    }

    /// The app with its clock standing still at the launch time: every time it reads, as when a note was made or
    /// edited, is the launch time. A run that compares what it shows from the clock, such as a note list row's time,
    /// with stored frames then shows the same however long it takes. New ids are numbered in the order they are
    /// made, so that notes edited at the one time keep the order they were made in under the edited order.
    #[must_use]
    pub fn with_clock_standing_still(self) -> Self {
        self.changed(|shell| shell.with_clock_standing_still())
    }

    /// Whether the clock stands still ([`Self::with_clock_standing_still`]).
    #[must_use]
    pub fn clock_stands_still(&self) -> bool {
        self.shell().clock_stands_still()
    }

    /// Whether the note list shows the answer to a search for what the search field holds, or nothing is searched.
    ///
    /// The search runs on the storage thread and the app never waits for it, so this is how a measurement sees that
    /// the answer is in.
    #[must_use]
    pub fn search_is_answered(&self) -> bool {
        self.shell().search_is_answered()
    }

    /// The rectangles the last frame filled behind the found word of the search hit opened last, in the order it drew them.
    ///
    /// A host sees the frame's pixels but not which of them mark the found word, so this is how a script sees where it was
    /// drawn.
    #[must_use]
    pub fn found_word_rects_drawn(&self) -> Vec<Rect> {
        self.shell().found_word_rects_drawn().to_vec()
    }

    /// How far right the strip of the notes sidebar, the notebook view and the info sidebar lies of where the notebook
    /// view fills the screen, or `None` where the sidebars lie beside the notebook view.
    ///
    /// A host sees the frames but not the strip, so this is how a script reads where a pan has taken it.
    #[must_use]
    pub fn strip_offset(&self) -> Option<f32> {
        self.shell().strip_offset()
    }

    /// The notes sidebar as it lies now, beside the notebook view or on the strip, or `None` before the app starts.
    ///
    /// A host sees the frames but not where a sidebar lies, so this is how a script sees how far one is open and
    /// how wide.
    #[must_use]
    pub fn notes_sidebar_place(&self) -> Option<interface_kit::SidebarPlace> {
        self.shell().notes_sidebar_place()
    }

    /// The info sidebar as it lies now, as for [`Self::notes_sidebar_place`].
    #[must_use]
    pub fn info_sidebar_place(&self) -> Option<interface_kit::SidebarPlace> {
        self.shell().info_sidebar_place()
    }

    /// The text column as it lies now: the part of the app area the notebook view lays its text in.
    ///
    /// A host sees the glyphs but not the column they are laid out in, so this is how a script sees where the
    /// sidebars leave it.
    #[must_use]
    pub fn text_column_rect(&self) -> Option<Rect> {
        self.shell().text_column_rect()
    }

    /// The same app, with `open` as the sidebars open at a first launch, in place of the notes sidebar alone.
    ///
    /// Scripts were written before there were sidebars, so this is how they keep the layouts their literals were
    /// worked out at.
    #[must_use]
    pub fn with_sidebars_at_first_launch(self, open: OpenSidebars) -> Self {
        self.changed(|shell| shell.with_sidebars_at_first_launch(open))
    }

    /// The app, syncing through `engine`: it tells the engine of its lifecycle and of each save, takes in each remote
    /// change the engine sends as another device's change to the library, and keeps the newest sync status.
    #[must_use]
    pub fn with_sync_engine(self, engine: SyncEngine) -> Self {
        self.changed(|shell| shell.with_sync_engine(engine))
    }

    /// The app, asking the host's key store for the engine under the names `services` gives, in place of
    /// [`KeyStoreServices::of_the_app`].
    #[must_use]
    pub fn with_key_store_services(self, services: KeyStoreServices) -> Self {
        self.changed(|shell| shell.with_key_store_services(services))
    }

    /// The newest sync status the engine told, or `None` when the app syncs nothing or was told no status yet.
    #[must_use]
    pub fn sync_status(&self) -> Option<SyncStatus> {
        self.shell().sync_status()
    }

    /// Every font the app draws text with, for a host to draw a glyph run of each in a frame it draws before the
    /// first, so that the graphics card's pipelines for text are ready by then.
    #[must_use]
    pub fn font_data(&self) -> Vec<::drawing::FontData> {
        self.shell().font_data()
    }

    /// The same app, drawing emoji, and text the bundled fonts cannot draw, in `emoji_font`: the platform's colour
    /// emoji font, which a program finds through its host, sized as the platform's text system sizes it. The bundled
    /// fonts alone draw a box for each code point of an emoji.
    ///
    /// The font is part of the layout fingerprint, so the app takes it before the host starts it.
    #[must_use]
    pub fn with_emoji_font(self, emoji_font: &host_contract::EmojiFont) -> Self {
        self.changed(|shell| shell.with_emoji_font(emoji_font))
    }

    /// The text size blocks are laid out in, in whole pixels.
    ///
    /// A frame shows text as glyphs, so this is how a script sees which size the person chose.
    #[must_use]
    pub fn text_size(&self) -> u16 {
        self.shell().text_size()
    }

    /// The same app, opening at the text size of the steps nearest `default_text_size` when the library holds none
    /// and going back to it with the key for the default text size, in place of the size the platform sets body
    /// text at (`Preferences::body_text_size`).
    ///
    /// A script is written at the text size its literals were worked out at, so this is how it keeps them whatever
    /// the platform's size.
    #[must_use]
    pub fn with_default_text_size(self, default_text_size: u16) -> Self {
        self.changed(|shell| shell.with_default_text_size(default_text_size))
    }

    /// How much of the viewport's height the last frame drew as paper where blocks belong that were not laid out
    /// yet, because storage had not sent them or they were waiting to be laid out.
    ///
    /// A frame shows such paper only as an absence of glyphs, so this is how a script and the speed run see it.
    #[must_use]
    pub fn drawn_paper_in_place_of_blocks(&self) -> u32 {
        self.shell().drawn_paper_in_place_of_blocks()
    }

    /// The app, laying out at most `amount` blocks that came from storage in one frame, in place of the app's own
    /// amount.
    ///
    /// A script that was written when every block read was laid out in the frame that read it keeps its literals
    /// with this.
    #[must_use]
    pub fn with_blocks_laid_out_in_a_frame(self, amount: usize) -> Self {
        self.changed(|shell| shell.with_blocks_laid_out_in_a_frame(amount))
    }

    /// The blocks loaded from storage, in notebook order.
    ///
    /// A host sees which blocks are drawn but not which are loaded, so this is how a test sees that blocks far from
    /// the viewport are let go of.
    #[must_use]
    pub fn loaded_blocks(&self) -> Vec<BlockId> {
        self.shell().loaded_blocks()
    }

    /// The viewport offset, or `None` until the notebook view is open.
    ///
    /// A host sees the frames but not the geometry of the notebook view, so this is how a script sees how far the
    /// notebook is scrolled.
    #[must_use]
    pub fn viewport_offset(&self) -> Option<u64> {
        self.shell().viewport_offset()
    }

    /// The blocks the last frame drew, top to bottom, with their block tops.
    ///
    /// A frame holds the blocks as glyphs at their places in the viewport, so this is how a script sees their block
    /// tops.
    #[must_use]
    pub fn drawn_blocks(&self) -> Vec<PlacedBlock> {
        self.shell().drawn_blocks().to_vec()
    }

    /// The numbers the last frame drew before its numbered items, top to bottom.
    ///
    /// A frame holds a number as glyphs, so this is how a script sees which numbers were drawn.
    #[must_use]
    pub fn drawn_list_numbers(&self) -> Vec<u32> {
        self.shell().drawn_list_numbers()
    }

    /// Reads the loaded blocks, in notebook order, with whether they reach either end of the notebook.
    ///
    /// A host sees the text input document but not the blocks behind it, so this is how a script sees their kinds,
    /// indents, texts and ids.
    pub fn with_loaded_run<R>(&self, read: impl FnOnce(notebook_editing::LoadedRun<'_>) -> R) -> R {
        read(self.shell().loaded_run())
    }
}

impl App for NotebookApp {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        self.kit.handle_event(event)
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
