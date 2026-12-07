use drawing::{Colour, DisplayList};
use geometry::{Rect, pixels_from_whole, whole_pixels_at_most, whole_pixels_nearest};
use host_contract::{
    EventOutcome, HostRequest, HostState, HostTime, PointerEvent, PointerKind, PointerPhase,
    PointerShape, ScrollDelta, ScrollEvent, ScrollPhase,
};
use interface_kit::{
    OpenSidebars as OpenSides, SidebarSide, SidebarWidthRange, SidebarWidths, Sidebars,
    SidebarsRoom, SidebarsSizes,
};
use notebook_drawing::{
    INFO_SIDEBAR_WIDTHS, LEAST_TEXT_COLUMN_WIDTH, LEAST_WINDOW_HEIGHT, LONGEST_TEXT_WIDTH,
    NOTES_SIDEBAR_WIDTHS, SIDE_MARGIN,
};
use notebook_editor::{Action, ChromeRegion, NamedAction, OpenSidebars, Sidebar};
use notebook_store::{SavedSidebar, SavedSidebars};
use notebook_view::ViewportAnchor;

mod warm_up;

use super::NotebookShell;
use super::describing::Described;
use super::toolbar::theme_for;
use crate::environment::TextColumn;

/// The sidebars beside the notebook view on a desktop or on a strip with it on a phone, and the text column they
/// leave it, as last laid out, with the menu bar that shows or hides them, as last asked of the host.
#[derive(Clone, Debug, Default)]
pub struct ShownSidebars {
    pub(super) sidebars: Option<Sidebars>,
    pub(super) strip: Option<interface_kit::Panes>,
    pub(super) strip_place: Option<interface_kit::PanesPlace>,
    pub(super) note_list: Option<notebook_notes_sidebar::NoteList>,
    pub(super) notes_sidebar_put_away: bool,
    pub(super) notebook_switcher: Option<notebook_notes_sidebar::NotebookSwitcher>,
    pub(super) notes_header: Option<notebook_notes_sidebar::NotesSidebarHeader>,
    pub(super) search_field: Option<notebook_notes_sidebar::SearchFieldPlace>,
    pub(super) strip_keyboard: Option<interface_kit::Eased>,
    laid_out_column: Option<TextColumn>,
    over_edge: bool,
    pub(super) info: Option<notebook_info_sidebar::InfoSidebar>,
    pub(super) info_sidebar_notes: Vec<notebook_info_sidebar::HeaderNote>,
    pub(super) info_sidebar_look: notebook_info_sidebar::InfoSidebarLook,
    pub(super) note_actions: notebook_info_sidebar::NoteActions,
    pub(super) chrome: super::chrome_fading::ChromeFading,
    pub(super) open_dialog: Option<super::dialogs::OpenDialog>,
    pub(super) note_row_menu: Option<notebook_notes_sidebar::NoteRowMenu>,
    pub(super) dialog_time: host_contract::HostTime,
    pub(super) menu_bar_asked: Option<Vec<host_contract::MenuBarMenu>>,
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
            .sidebars
            .as_ref()
            .map_or_else(|| self.strip_places(), |sidebars| Some(sidebars.places()))
    }

    /// The text column as it lies now: the part of the app area the notebook view lays its text in.
    ///
    /// A host sees the glyphs but not the column they are laid out in, so this is how a script sees where the
    /// sidebars leave it.
    #[must_use]
    pub fn text_column_rect(&self) -> Option<Rect> {
        let state = self.host_state?;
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

    pub(super) fn text_column(&self, state: HostState) -> TextColumn {
        self.sidebar_places().map_or_else(
            || TextColumn::whole_area(state),
            |places| {
                let middle = places.middle;
                TextColumn {
                    left: middle.origin.x,
                    width: u16::try_from(whole_pixels_at_most(middle.size.width)).unwrap_or(0),
                }
            },
        )
    }

    pub(super) fn picture(&self, state: HostState) -> notebook_drawing::ViewportPicture {
        crate::environment::picture(state, self.text_column(state))
    }

    pub(super) fn text_layout_environment(
        &self,
        state: HostState,
        text_size: u16,
    ) -> text_layout::TextLayoutEnvironment {
        crate::environment::text_layout_environment(self.text_column(state), text_size)
    }

    pub(super) fn note_text_column_laid_out(&mut self, state: HostState) {
        self.sidebars.laid_out_column = Some(self.text_column(state));
    }

    pub(super) fn sidebars_hold(&self, point: geometry::Point) -> bool {
        self.strip_holds(point)
            || self.sidebars.sidebars.as_ref().is_some_and(|sidebars| {
                let places = sidebars.places();
                places.left.shown.contains(point)
                    || places.right.shown.contains(point)
                    || [SidebarSide::Left, SidebarSide::Right]
                        .into_iter()
                        .filter_map(|side| sidebars.button_place(side))
                        .any(|place| place.contains(point))
            })
    }

    pub(super) fn open_sidebars(&mut self, state: HostState, time: HostTime) {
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
        let sidebars = Sidebars::new(sizes(), widths, theme_for(state))
            .with_buttons(true, true)
            .opened(sides_of(open), room(state), time);
        self.sidebars.sidebars = Some(sidebars);
        self.advance_chrome(time);
        self.note_text_column_laid_out(state);
        self.make_notebook_switcher();
        self.make_note_list(time);
    }

    pub(super) fn follow_room_with_sidebars(&mut self, state: HostState, time: HostTime) {
        if let Some(sidebars) = self.sidebars.sidebars.as_mut() {
            sidebars.lay_out(room(state), time);
        }
        self.follow_room_with_strip(state);
    }

    pub(super) fn follow_open_sidebars(&mut self, before: OpenSidebars, time: HostTime) {
        let open = self.model.open_sidebars();
        if open == before {
            return;
        }
        if self.follow_open_sidebars_on_the_strip(sides_of(open), time) {
            return;
        }
        let Some(sidebars) = self.sidebars.sidebars.as_mut() else {
            return;
        };
        sidebars.set_open(sides_of(open), time);
        self.keep_sidebars_for_saving();
        self.follow_text_column();
    }

    pub(super) fn advance_sidebars(&mut self, time: HostTime) {
        if let Some(sidebars) = self.sidebars.sidebars.as_mut() {
            sidebars.advance(time);
        }
        self.follow_text_column();
    }

    pub(super) fn follow_text_column(&mut self) {
        let (Some(state), Some(_)) = (self.host_state, self.sidebar_places()) else {
            return;
        };
        let column = self.text_column(state);
        let before = self.sidebars.laid_out_column.replace(column);
        if before.is_some_and(|before| before.width != column.width) {
            let kept: Option<ViewportAnchor> = self
                .view
                .as_ref()
                .and_then(notebook_view::NotebookView::viewport_anchor);
            self.lay_out_anew(kept);
            self.requests.push(HostRequest::Frame);
            self.report_own_change(false);
        } else if before != Some(column) {
            self.requests.push(HostRequest::Frame);
            self.place_input_again_after_a_move_within_a_device_pixel();
        }
    }

    pub(super) fn sidebars_take_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        let sidebars = self.sidebars.sidebars.as_mut()?;
        let widths = sidebars.widths();
        let response = sidebars.handle_pointer(pointer, time);
        let in_a_panel = pointer.phase == PointerPhase::Down
            && [sidebars.places().left.shown, sidebars.places().right.shown]
                .iter()
                .any(|shown| shown.contains(pointer.position));
        if response.redraw {
            self.requests.push(HostRequest::Frame);
        }
        if sidebars.widths() != widths {
            self.keep_sidebars_for_saving();
            self.follow_text_column();
        }
        let was_over_edge = std::mem::replace(&mut self.sidebars.over_edge, response.over_edge);
        if response.over_edge {
            self.ask_for_pointer_shape(PointerShape::ResizeSideways);
        } else if was_over_edge {
            self.ask_for_pointer_shape(PointerShape::Arrow);
        }
        let toggled = response.toggled.map(|side| match side {
            SidebarSide::Left => Sidebar::Notes,
            SidebarSide::Right => Sidebar::Info,
        });
        if let Some(sidebar) = toggled {
            self.end_composition_for_own_change();
            self.apply_action(Action::Named(NamedAction::ToggleSidebar(sidebar)), time);
        }
        (response.taken || response.over_edge || in_a_panel).then_some(EventOutcome::Handled)
    }

    pub(super) fn scroll_may_be_a_swipe(&self, scroll: &ScrollEvent) -> bool {
        let Some(sidebars) = self.sidebars.sidebars.as_ref() else {
            return false;
        };
        let delta = match scroll.delta {
            ScrollDelta::Lines(lines) | ScrollDelta::Pixels(lines) => lines,
        };
        delta.x.abs() > delta.y.abs()
            || (scroll.phase == ScrollPhase::FingerEnd && sidebars.is_swiped())
    }

    pub(super) fn sidebars_take_scroll(
        &mut self,
        scroll: &ScrollEvent,
        line_length: f32,
        time: HostTime,
    ) -> bool {
        let Some(sidebars) = self.sidebars.sidebars.as_mut() else {
            return false;
        };
        let response = sidebars.handle_scroll(scroll, line_length, time);
        if response.redraw {
            self.requests.push(HostRequest::Frame);
            self.follow_text_column();
        }
        if let Some(open) = response.settled_open {
            self.apply_action(
                Action::SettleSidebars(OpenSidebars {
                    notes: open.left,
                    info: open.right,
                }),
                time,
            );
        }
        response.taken
    }

    pub(super) fn describe_sidebars(
        &self,
        described: Described,
        descriptions: &mut interface_kit::ControlDescriptions,
    ) {
        self.describe_strip(descriptions);
        let Some(sidebars) = self.sidebars.sidebars.as_ref() else {
            self.describe_note_list(described, descriptions);
            self.describe_info_sidebar(descriptions);
            return;
        };
        for (side, sidebar, button) in [
            (
                SidebarSide::Left,
                ("notes sidebar", "Notes Sidebar"),
                ("notes sidebar button", "Show Notes Sidebar"),
            ),
            (
                SidebarSide::Right,
                ("info sidebar", "Info Sidebar"),
                ("info sidebar button", "Show Info Sidebar"),
            ),
        ] {
            let described = sidebars.describe_side(
                side,
                (interface_kit::ControlId::new(sidebar.0, 0), sidebar.1),
                (interface_kit::ControlId::new(button.0, 0), button.1),
            );
            for description in described {
                descriptions.push(description);
            }
        }
        self.describe_note_list(described, descriptions);
        self.describe_info_sidebar(descriptions);
    }

    pub(super) fn draw_sidebars(&self, paper: Colour, display_list: &mut DisplayList) {
        let Some(sidebars) = self.sidebars.sidebars.as_ref() else {
            return;
        };
        let mut notes = DisplayList::new();
        sidebars.draw_panel(SidebarSide::Left, paper, &mut notes);
        self.draw_faded_chrome(ChromeRegion::Sidebar(Sidebar::Notes), notes, display_list);
        let mut info = DisplayList::new();
        sidebars.draw_panel(SidebarSide::Right, paper, &mut info);
        self.draw_faded_chrome(ChromeRegion::Sidebar(Sidebar::Info), info, display_list);
        for (side, sidebar) in [
            (SidebarSide::Left, Sidebar::Notes),
            (SidebarSide::Right, Sidebar::Info),
        ] {
            let mut button = DisplayList::new();
            sidebars.draw_button(side, &mut button);
            self.draw_faded_chrome(ChromeRegion::SidebarButton(sidebar), button, display_list);
        }
    }

    pub(super) fn drain_sidebar_requests(&mut self) {
        if let Some(sidebars) = self.sidebars.sidebars.as_mut() {
            sidebars.drain_requests(&mut self.requests);
        }
        self.chrome_frames();
        if self
            .sidebars
            .strip
            .as_ref()
            .is_some_and(|strip| !strip.is_still())
        {
            self.requests.push(HostRequest::Frame);
        }
        self.drain_note_list_requests();
        if let Some(switcher) = self.sidebars.notebook_switcher.as_mut() {
            switcher.drain_requests(&mut self.requests);
        }
        if let Some(header) = self.sidebars.notes_header.as_mut() {
            header.drain_requests(&mut self.requests);
        }
        self.sidebars
            .note_actions
            .drain_requests(self.last_event_time, &mut self.requests);
        self.drain_dialog_requests();
        self.ask_for_menu_bar();
    }

    fn keep_sidebars_for_saving(&mut self) {
        let Some(sidebars) = self.sidebars.sidebars.as_ref() else {
            return;
        };
        let open = self.model.open_sidebars();
        let widths = sidebars.widths();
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

fn sizes() -> SidebarsSizes {
    SidebarsSizes {
        left: range_of(NOTES_SIDEBAR_WIDTHS),
        right: range_of(INFO_SIDEBAR_WIDTHS),
        middle_widest: f32::from(LONGEST_TEXT_WIDTH + SIDE_MARGIN * 2),
        middle_least: f32::from(LEAST_TEXT_COLUMN_WIDTH),
        least_height: f32::from(LEAST_WINDOW_HEIGHT),
    }
}

fn range_of(widths: notebook_drawing::SidebarWidths) -> SidebarWidthRange {
    SidebarWidthRange {
        least: f32::from(widths.least),
        most: f32::from(widths.most),
    }
}

pub(super) const fn sides_of(open: OpenSidebars) -> OpenSides {
    OpenSides {
        left: open.notes,
        right: open.info,
    }
}

const fn room(state: HostState) -> SidebarsRoom {
    SidebarsRoom {
        area: state.area.size,
        window_growth: state.abilities.window_growth,
        reduce_motion: state.preferences.reduce_motion,
        window_buttons: state.area.window_buttons,
    }
}

impl NotebookShell {
    /// Whether the sidebars lie beside the notebook view, as on a desktop.
    #[must_use]
    pub const fn sidebars_beside(&self) -> bool {
        self.sidebars.sidebars.is_some()
    }

    /// Where the side panels' contents and the part between them lie, where the sidebars lie beside the notebook
    /// view.
    #[must_use]
    pub fn side_panels_place(&self) -> interface_kit::SidePanelsPlace {
        self.sidebars
            .sidebars
            .as_ref()
            .map_or_else(interface_kit::SidePanelsPlace::default, |sidebars| {
                let places = sidebars.places();
                interface_kit::SidePanelsPlace {
                    left: places.left.content,
                    middle: places.middle,
                    right: places.right.content,
                }
            })
    }
}

/// `place` in the sidebar's own coordinates, where its views lay it out: its content at the origin, all of it shown.
pub(super) fn own_place(place: interface_kit::SidebarPlace) -> interface_kit::SidebarPlace {
    let content = geometry::Rect::new(geometry::Point::new(0.0, 0.0), place.content.size);
    interface_kit::SidebarPlace {
        content,
        shown: content,
        progress: place.progress,
    }
}
