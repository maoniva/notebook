use geometry::{Point, Rect};
use host_contract::InputSelection;
use interface_kit::{LayerKind, LayersOff};
use notebook_editor::{ChromeRegion, InterfaceModel, OpenSidebars};
use notebook_model::{BlockId, Selection, SettingValue};
use notebook_settings::Setting;
use notebook_store::NoteSummary;
use notebook_sync_contract::{SyncEngine, SyncStatus};
use notebook_view::{PlacedBlock, ViewportAnchor};

use super::NotebookApp;
use crate::key_store_services::KeyStoreServices;
use crate::shell::{DrawnToolbarControl, NotebookShell};

impl NotebookApp {
    /// The app with the kinds of layer `layers_off` off, asked for before a host starts it.
    ///
    /// A frame shows the same either way, except that a view inside an off layer may lie a device pixel away while the
    /// layer is moved by part of a device pixel, so this is for a script and a measurement to compare the two.
    ///
    /// With [`LayerKind::LeafContent`] off the notebook view draws only what shows of it, and not a viewport beyond.
    #[must_use]
    pub fn with_layers_off(self, layers_off: LayersOff) -> Self {
        let app = Self {
            kit: self.kit.with_layers_off(layers_off),
            ..self
        };
        if layers_off.holds(LayerKind::LeafContent) {
            app.changed(NotebookShell::draw_only_what_shows_of_the_notebook_view)
        } else {
            app
        }
    }

    /// The name of the view that declares the layer of `key`, or `None` when no view does.
    ///
    /// A layer group carries only its key, so the script runner's layer checks name the one at fault through this.
    #[must_use]
    pub fn name_of_layer(&self, key: u64) -> Option<String> {
        self.kit.name_of_layer(key)
    }

    /// How many times the derived value named `name` has run, or `None` when there is none.
    ///
    /// A derived value that runs again to the same result changes no frame, so this is how a test sees that it did not
    /// run for nothing.
    #[must_use]
    pub fn derived_value_runs(&self, name: &str) -> Option<u64> {
        reactive_values::derived_value_runs(name)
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
        self.kit.focused_field_selection()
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
    /// dragged list item, window focus and the rest of what `GLOSSARY.md` lists for it.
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

    /// How opaque the app put the toolbar in the last frame, from 0 for not drawn to 255 for drawn whole, as it fades
    /// in and out.
    ///
    /// A toolbar placed but faded to nothing is not in the display list, so this tells a script's checks that one is
    /// placed though none is drawn.
    #[must_use]
    pub fn drawn_toolbar_opacity(&self) -> u8 {
        self.shell().drawn_toolbar_opacity()
    }

    /// Where the new note control's button is placed while its bar shows, or the pull's, or `None` when neither shows.
    ///
    /// A frame holds the control as shapes, so this is how a script finds it to press.
    #[must_use]
    pub fn drawn_new_note_control(&self) -> Option<Rect> {
        self.shell().drawn_new_note_control()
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
    /// room kept below the last note for an on-screen keyboard. Where that note's bottom margin is
    /// shorter than the new note control's place, the room holds the control too.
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
        self.changed(NotebookShell::with_clock_standing_still)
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
    /// first, so that the graphics card's pipelines for text are ready by then. EB Garamond and the
    /// system's own font are among them only once a paragraph was laid out in them.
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

    /// The same app, setting text in the system's own font from `files`, which a program finds through its host. They
    /// are opened when a paragraph is first set in it. Without them, and when they cannot be read, such text is set in
    /// Inter.
    #[must_use]
    pub fn with_system_font_files(self, files: &host_contract::SystemFontFiles) -> Self {
        self.changed(|shell| shell.with_system_font_files(files))
    }

    /// The app, keeping a record of the actions applied for each frame from its first, for [`Self::actions_applied`].
    #[must_use]
    pub fn with_actions_applied_kept(mut self) -> Self {
        self.kit.keep_actions_applied();
        self
    }

    /// The actions applied for the last frame, since the frame before it, in the order they were applied, as `app:`
    /// and the action, once [`Self::with_actions_applied_kept`] asked for them; a host's event the app's other events
    /// took reads as `app: Event(HostEvent { .. })`.
    #[must_use]
    pub fn actions_applied(&self) -> &[String] {
        self.kit.actions_applied()
    }

    /// The text size blocks are laid out in, in whole pixels: the one in effect in the current notebook.
    ///
    /// A frame shows text as glyphs, so this is how a script sees which size the person chose.
    #[must_use]
    pub fn text_size(&self) -> u16 {
        self.shell().text_size()
    }

    /// The value of a setting in effect in the current notebook, or `None` until the settings are read at launch.
    ///
    /// Most settings show only in how a frame is laid out and drawn, so this is how a script names the value itself.
    #[must_use]
    pub fn setting_in_effect(&self, setting: &Setting) -> Option<SettingValue> {
        self.shell().settings_in_effect()?.value(setting)
    }

    /// The library's own value of a setting, or `None` where it holds none.
    ///
    /// A notebook's own value hides the library's from what is drawn, so this is how a script sees both.
    #[must_use]
    pub fn library_setting(&self, setting: &Setting) -> Option<SettingValue> {
        self.shell().library_setting(setting)
    }

    /// The same app, reading `body_text_size` as the platform's size of body text, which a library and a notebook
    /// with no text size of their own lay out at and the key for the default text size goes back to, in place of the
    /// one the host reports (`Preferences::body_text_size`).
    ///
    /// A script is written at the text size its literals were worked out at, so this is how it keeps them whatever
    /// the platform's size.
    #[must_use]
    pub fn with_default_text_size(self, body_text_size: u16) -> Self {
        self.changed(|shell| shell.with_default_text_size(body_text_size))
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

    /// The blocks whose drawing ran for the last frame, in the order they were drawn; the others in the viewport were
    /// drawn as their layouts kept them.
    ///
    /// A block drawn again looks like one drawn as it was kept, so this is how a test sees that a frame draws only
    /// the blocks that changed.
    #[must_use]
    pub fn blocks_drawn_again(&self) -> Vec<BlockId> {
        self.shell().blocks_drawn_again().to_vec()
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
