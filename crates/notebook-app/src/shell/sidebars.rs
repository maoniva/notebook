use geometry::{Rect, pixels_from_whole, whole_pixels_at_most, whole_pixels_nearest};
use host_contract::{
    HostRequest, HostState, HostTime, PointerKind, PointerPhase, PointerShape, ScrollDelta,
    ScrollEvent, ScrollPhase,
};
use interface_kit::{
    OpenSidebars as OpenSides, SidePanelsEdgePointer, SidePanelsPlace, SidePanelsRoom,
    SidePanelsSizes, SidePanelsStart, SidebarSide, SidebarWidthRange, SidebarWidths,
};
use notebook_drawing::{
    DEFAULT_SIDE_MARGIN, DEFAULT_TEXT_WIDTH, INFO_SIDEBAR_WIDTHS, LEAST_TEXT_COLUMN_WIDTH,
    LEAST_WINDOW_HEIGHT, NOTES_SIDEBAR_WIDTHS, TextColumn, TextLayoutEnvironment,
};
use notebook_editor::{Action, NamedAction, OpenSidebars, Sidebar};
use notebook_store::{SavedSidebar, SavedSidebars};
use notebook_view::ViewportAnchor;

mod warm_up;

use super::NotebookShell;
use super::note_list::NoteListAwaits;
use super::toolbar::theme_for;
use crate::environment::area_width;
use crate::time_zone::time_zone_from_offsets;

/// The sidebars beside the notebook view on a desktop or on a strip with it on a phone, and the text column they
/// leave it, as last laid out, with the menu bar that shows or hides them, as last asked of the host.
#[derive(Clone, Debug, Default)]
pub struct ShownSidebars {
    pub(super) time_zone: notebook_model::TimeZone,
    pub(super) side_panels_place: Option<SidePanelsPlace>,
    pub(super) side_panels_started: bool,
    pub(super) strip_place: Option<interface_kit::PanesPlace>,
    pub(super) strip_laid_out: bool,
    pub(super) note_list_awaits: NoteListAwaits,
    pub(super) note_list: Option<notebook_notes_sidebar::NoteList>,
    pub(super) notes_sidebar_put_away: bool,
    pub(super) notebook_switcher: Option<notebook_notes_sidebar::NotebookSwitcher>,
    pub(super) notes_header: Option<notebook_notes_sidebar::NotesSidebarHeader>,
    pub(super) controls: Option<notebook_notes_sidebar::NotesSidebarControls>,
    pub(super) search_button_growing: super::notes_sidebar_controls::SearchButtonGrowing,
    laid_out_column: Option<TextColumn>,
    pub(super) info: Option<notebook_info_sidebar::InfoSidebar>,
    pub(super) info_sidebar_notes: Vec<notebook_info_sidebar::HeaderNote>,
    pub(super) info_sidebar_look: notebook_info_sidebar::InfoSidebarLook,
    pub(super) note_actions: Option<notebook_info_sidebar::NoteActionsOverlay>,
    pub(super) pressed_switch_label: Option<notebook_info_sidebar::PressedSwitchLabel>,
    pub(super) room_for_last_note_info_header: u32,
    pub(super) settings_pane_after_slide: super::info_sidebar_controls::SettingsPaneAfterSlide,
    pub(super) note_actions_asks: Option<notebook_notes_sidebar::NoteDialogAsks>,
    pub(super) chrome: super::chrome_fading::ChromeFading,
    pub(super) note_row_menu: Option<notebook_notes_sidebar::NoteRowMenu>,
    pub(super) notes_sidebar_menu: Option<notebook_notes_sidebar::NotesSidebarMenu>,
    pub(super) notes_sidebar_dialog: Option<notebook_notes_sidebar::NotesSidebarDialog>,
    pub(super) warm_up_dialog: Option<interface_kit::DialogContent>,
}

impl ShownSidebars {
    pub(super) const fn started_side_panels(&self) -> Option<SidePanelsPlace> {
        if self.side_panels_started {
            self.side_panels_place
        } else {
            None
        }
    }

    pub(super) const fn laid_out_strip(&self) -> Option<interface_kit::PanesPlace> {
        if self.strip_laid_out {
            self.strip_place
        } else {
            None
        }
    }
}

impl NotebookShell {
    /// The notes sidebar as it lies now, beside the notebook view or on the strip, or `None` before the app starts.
    ///
    /// A host sees the frames but not where a sidebar lies, so this is how a script sees how far one is open and
    /// how wide.
    #[must_use]
    pub fn notes_sidebar_place(&self) -> Option<interface_kit::SidebarPlace> {
        Some(self.sidebar_places()?.left)
    }

    /// The info sidebar as it lies now, as for [`Self::notes_sidebar_place`].
    #[must_use]
    pub fn info_sidebar_place(&self) -> Option<interface_kit::SidebarPlace> {
        Some(self.sidebar_places()?.right)
    }

    pub(super) fn sidebar_places(&self) -> Option<interface_kit::SidebarPlaces> {
        self.sidebars
            .started_side_panels()
            .map_or_else(|| self.strip_places(), |panels| Some(panels.places()))
    }

    /// The text column as it lies now: the part of the app area the notebook view lays its text in.
    ///
    /// A host sees the glyphs but not the column they are laid out in, so this is how a script sees where the
    /// sidebars leave it.
    #[must_use]
    pub fn text_column_rect(&self) -> Option<Rect> {
        let state = self.host_state.as_ref()?;
        let column = self.text_column(state);
        Some(Rect::new(
            geometry::Point::new(column.left, 0.0),
            geometry::Size::new(f32::from(column.width), state.area.size.height),
        ))
    }

    /// Opens the sidebars `open` at a first launch, in place of the notes sidebar alone.
    ///
    /// Scripts were written before there were sidebars, so this is how they keep the layouts their literals were
    /// worked out at.
    pub const fn with_sidebars_at_first_launch(&mut self, open: OpenSidebars) {
        self.sidebars_at_first_launch = open;
    }

    pub(super) fn text_column(&self, state: &HostState) -> TextColumn {
        let widest_text = self.widest_text(state);
        let sides = self.text_column_sides(state);
        self.sidebar_places().map_or_else(
            || TextColumn::whole_area(area_width(state), widest_text, sides),
            |places| {
                let middle = places.middle;
                TextColumn {
                    left: middle.origin.x,
                    width: u16::try_from(whole_pixels_at_most(middle.size.width)).unwrap_or(0),
                    widest_text,
                    sides,
                }
            },
        )
    }

    pub(super) fn picture(&self, state: &HostState) -> notebook_drawing::ViewportPicture {
        crate::environment::picture(state, self.text_column(state), self.note_separator_look())
    }

    pub(super) fn text_layout_environment(&self, state: &HostState) -> TextLayoutEnvironment {
        self.text_column(state)
            .text_layout_environment(self.type_settings())
    }

    pub(super) fn text_layout_environment_now(&self) -> Option<TextLayoutEnvironment> {
        Some(self.text_layout_environment(self.host_state.as_ref()?))
    }

    pub(super) fn note_text_column_laid_out_now(&mut self) {
        if let Some(state) = self.host_state.clone() {
            self.note_text_column_laid_out(&state);
        }
    }

    pub(super) fn let_side_panels_follow_the_text_width(&self) {
        if let (Some(panels), Some(state)) = (
            self.sidebars.started_side_panels(),
            self.host_state.as_ref(),
        ) {
            panels.set_middle_widest(middle_width_for(self.widest_text(state)));
        }
    }

    pub(super) fn note_text_column_laid_out(&mut self, state: &HostState) {
        self.sidebars.laid_out_column = Some(self.text_column(state));
    }

    pub(super) fn desktop_sidebar_holds(&self, point: geometry::Point) -> bool {
        self.sidebars
            .started_side_panels()
            .is_some_and(|panels| panels.places().a_sidebar_shows_at(point))
    }

    pub(super) fn sidebar_edge_holds(&self, point: geometry::Point) -> bool {
        self.sidebars.started_side_panels().is_some_and(|panels| {
            [SidebarSide::Left, SidebarSide::Right]
                .into_iter()
                .any(|side| panels.edge_holds(side, point))
        })
    }

    pub(super) fn sidebar_button_holds(&self, point: geometry::Point) -> bool {
        self.sidebars.started_side_panels().is_some_and(|panels| {
            [SidebarSide::Left, SidebarSide::Right]
                .into_iter()
                .any(|side| panels.button_place(side).contains(point))
        })
    }

    /// Keeps `place`, the side panels' place, made with the root's values, for the sidebars to lie at once the host
    /// says the pointer is not a finger.
    pub const fn keep_side_panels_place(&mut self, place: SidePanelsPlace) {
        self.sidebars.side_panels_place = Some(place);
    }

    pub(super) fn open_sidebars(&mut self, state: &HostState, time: HostTime) {
        if state.abilities.primary_pointer == PointerKind::Finger {
            self.open_strip(state, time);
            return;
        }
        let saved = self.library.sidebars_at_open();
        let first = self.sidebars_at_first_launch;
        let open = OpenSidebars {
            notes: saved.notes.map_or(first.notes, |notes| notes.open),
            info: saved.info.map_or(first.info, |info| info.open),
        };
        self.model = self.model.clone().with_open_sidebars(open);
        let width = |saved: Option<SavedSidebar>, first: u16| {
            saved.map_or_else(
                || f32::from(first),
                |saved| pixels_from_whole(i32::try_from(saved.width).unwrap_or(i32::MAX)),
            )
        };
        let widths = SidebarWidths {
            left: width(saved.notes, NOTES_SIDEBAR_WIDTHS.first),
            right: width(saved.info, INFO_SIDEBAR_WIDTHS.first),
        };
        let place = self.sidebars.side_panels_place.expect(
            "the side panels' place is made with the root's values, before the host starts the app",
        );
        let start = SidePanelsStart {
            open: sides_of(open),
            widths,
            room: room(state),
            theme: theme_for(state),
        };
        place.start(&start, time);
        self.sidebars.side_panels_started = true;
        self.let_side_panels_follow_the_text_width();
        self.advance_chrome(time);
        self.note_text_column_laid_out(state);
        self.make_notebook_switcher();
        self.make_note_list(time);
    }

    pub(super) fn follow_room_with_sidebars(&mut self, state: &HostState, time: HostTime) {
        if let Some(panels) = self.sidebars.started_side_panels()
            && panels.lay_out(room(state), time)
        {
            self.keep_sidebars_for_saving();
        }
        self.follow_room_with_strip(state);
    }

    pub(super) fn follow_time_zone(&mut self, before: Option<&HostState>, state: &HostState) {
        let time_zone = &state.preferences.time_zone;
        if before.is_none_or(|before| before.preferences.time_zone != *time_zone) {
            self.sidebars.time_zone = time_zone_from_offsets(time_zone);
        }
    }

    pub(super) fn follow_appearance(&mut self, before: Option<&HostState>, state: &HostState) {
        let appearance = state.preferences.appearance;
        if before.is_some_and(|before| before.preferences.appearance == appearance) {
            return;
        }
        if let Some(panels) = self.sidebars.started_side_panels() {
            panels.set_theme(theme_for(state));
        }
        let theme = theme_for(state).for_pointer(state.abilities.primary_pointer);
        if let Some(note_list) = self.sidebars.note_list.as_mut() {
            note_list.set_theme(theme);
        }
        if let Some(header) = self.sidebars.notes_header.as_mut() {
            header.set_theme(theme);
        }
        if let Some(switcher) = self.sidebars.notebook_switcher.as_mut() {
            switcher.set_theme(theme);
        }
    }

    pub(super) fn follow_open_sidebars(&mut self, before: OpenSidebars, time: HostTime) {
        let open = self.model.open_sidebars();
        if open == before {
            return;
        }
        if self.follow_open_sidebars_on_the_strip(sides_of(open), time) {
            return;
        }
        let Some(panels) = self.sidebars.started_side_panels() else {
            return;
        };
        panels.set_open(sides_of(open), time);
        self.keep_sidebars_for_saving();
        self.follow_text_column();
    }

    pub(super) fn advance_sidebars(&mut self, time: HostTime) {
        if let Some(panels) = self.sidebars.started_side_panels() {
            panels.advance(time);
        }
        self.follow_text_column();
        self.follow_room_for_last_note_info_header(time);
        self.open_settings_pane_once_the_strip_rests(time);
    }

    pub(super) fn follow_text_column(&mut self) {
        let (Some(state), Some(_)) = (self.host_state.as_ref(), self.sidebar_places()) else {
            return;
        };
        let column = self.text_column(state);
        if self.sidebars.laid_out_column == Some(column) {
            return;
        }
        let type_settings = self.type_settings();
        let before = self.sidebars.laid_out_column.replace(column);
        if before.is_some_and(|before| {
            before.width != column.width
                || before.text_layout_environment(type_settings)
                    != column.text_layout_environment(type_settings)
        }) {
            let kept: Option<ViewportAnchor> = self
                .view
                .as_ref()
                .and_then(notebook_view::NotebookView::viewport_anchor);
            self.lay_out_anew(kept);
            self.requests.push(HostRequest::Frame);
            self.report_own_change(false);
        } else {
            self.requests.push(HostRequest::Frame);
            self.place_input_again_after_a_move_within_a_device_pixel();
        }
    }

    /// Follows a pointer event the side panels view gave a sidebar's inner edge: a width it dragged to is kept and the
    /// text column follows it, and the pointer is shaped for resizing sideways while over the edge or dragging it.
    pub fn follow_sidebar_edge_pointer(&mut self, edge: &SidePanelsEdgePointer) {
        if edge.set_a_width {
            self.keep_sidebars_for_saving();
            self.follow_text_column();
        }
        if edge.over_edge {
            self.ask_for_pointer_shape(PointerShape::ResizeSideways);
        } else if edge.pointer.phase == PointerPhase::Leave {
            self.show_pointer_shape(edge.pointer.position);
        }
    }

    pub(super) fn scroll_may_be_a_swipe(&self, scroll: &ScrollEvent) -> bool {
        let Some(panels) = self.sidebars.started_side_panels() else {
            return false;
        };
        let delta = match scroll.delta {
            ScrollDelta::Lines(lines) | ScrollDelta::Pixels(lines) => lines,
        };
        delta.x.abs() > delta.y.abs()
            || (scroll.phase == ScrollPhase::FingerEnd && panels.is_swiped())
    }

    pub(super) fn sidebars_take_scroll(
        &mut self,
        scroll: &ScrollEvent,
        line_length: f32,
        time: HostTime,
    ) -> bool {
        let Some(panels) = self.sidebars.started_side_panels() else {
            return false;
        };
        let swipe = panels.take_swipe(scroll, line_length, time);
        if swipe.taken {
            self.follow_text_column();
        }
        if let Some(open) = swipe.settled_open {
            self.apply_action(
                Action::SettleSidebars(OpenSidebars {
                    notes: open.left,
                    info: open.right,
                }),
                time,
            );
        }
        swipe.taken
    }

    /// Whether `sidebar` is open, as its button is described.
    #[must_use]
    pub const fn sidebar_open(&self, sidebar: Sidebar) -> bool {
        let open = self.model.open_sidebars();
        match sidebar {
            Sidebar::Notes => open.notes,
            Sidebar::Info => open.info,
        }
    }

    /// Opens or closes `sidebar`, as a press of its button does.
    pub fn press_sidebar_button(&mut self, sidebar: Sidebar) {
        let time = self.last_event_time;
        self.end_composition_for_own_change();
        self.apply_action(Action::Named(NamedAction::ToggleSidebar(sidebar)), time);
    }

    pub(super) fn drain_sidebar_requests(&mut self) {
        if let Some(panels) = self.sidebars.started_side_panels() {
            panels.drain_requests(&mut self.requests);
        }
        self.chrome_frames();
        if self
            .sidebars
            .laid_out_strip()
            .is_some_and(|strip| !strip.is_still())
        {
            self.requests.push(HostRequest::Frame);
        }
        self.ask_for_menu_bar();
    }

    fn keep_sidebars_for_saving(&mut self) {
        let Some(panels) = self.sidebars.started_side_panels() else {
            return;
        };
        let open = self.model.open_sidebars();
        let widths = panels.widths();
        let whole = |width: f32| {
            u32::try_from(whole_pixels_nearest(f64::from(width)))
                .unwrap_or(1)
                .max(1)
        };
        self.library.keep_sidebars(SavedSidebars {
            notes: Some(SavedSidebar {
                open: open.notes,
                width: whole(widths.left),
            }),
            info: Some(SavedSidebar {
                open: open.info,
                width: whole(widths.right),
            }),
        });
    }
}

/// The lengths the side panels keep to.
pub fn side_panels_sizes() -> SidePanelsSizes {
    SidePanelsSizes {
        left: range_of(NOTES_SIDEBAR_WIDTHS),
        right: range_of(INFO_SIDEBAR_WIDTHS),
        middle_widest: middle_width_for(DEFAULT_TEXT_WIDTH),
        middle_least: f32::from(LEAST_TEXT_COLUMN_WIDTH),
        least_height: f32::from(LEAST_WINDOW_HEIGHT),
    }
}

fn middle_width_for(widest_text: u16) -> f32 {
    f32::from(widest_text + DEFAULT_SIDE_MARGIN * 2)
}

fn range_of(widths: notebook_drawing::SidebarWidths) -> SidebarWidthRange {
    SidebarWidthRange {
        least: f32::from(widths.least),
        most: f32::from(widths.most),
    }
}

pub const fn side_of(sidebar: Sidebar) -> SidebarSide {
    match sidebar {
        Sidebar::Notes => SidebarSide::Left,
        Sidebar::Info => SidebarSide::Right,
    }
}

pub(super) const fn sides_of(open: OpenSidebars) -> OpenSides {
    OpenSides {
        left: open.notes,
        right: open.info,
    }
}

const fn room(state: &HostState) -> SidePanelsRoom {
    SidePanelsRoom {
        area: state.area.size,
        window_growth: state.abilities.window_growth,
        reduce_motion: state.preferences.reduce_motion,
        window_buttons: state.area.window_buttons,
        scale: state.area.scale,
    }
}

impl NotebookShell {
    /// Whether the sidebars lie beside the notebook view, as on a desktop.
    #[must_use]
    pub const fn sidebars_beside(&self) -> bool {
        self.sidebars.started_side_panels().is_some()
    }
}

pub(super) const fn place_in_own_coordinates(
    place: interface_kit::SidebarPlace,
) -> interface_kit::SidebarPlace {
    let content = geometry::Rect::new(geometry::Point::new(0.0, 0.0), place.content.size);
    interface_kit::SidebarPlace {
        content,
        shown: content,
        progress: place.progress,
    }
}
