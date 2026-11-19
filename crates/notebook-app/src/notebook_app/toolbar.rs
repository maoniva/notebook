use drawing::DisplayList;
use geometry::{Point, Rect, Size, pixels_from_whole, whole_pixels_covering};
use host_contract::{
    Appearance, EventOutcome, HostRequest, HostState, HostTime, PointerEvent, ScrollerMotion,
};
use interface_kit::Theme;
use notebook_editor::{Action, formats_throughout};
use notebook_model::{BlockId, Kind, Selection, TextPosition};
use notebook_toolbar::{
    SelectionOnScreen, Toolbar, ToolbarPlacement, ToolbarRoom, ToolbarState, placement_input,
    toolbar_reach_below_caret,
};

use super::NotebookApp;

const ROOM_BESIDE_TOOLBAR_ON_BOTH_SIDES: f32 = 24.0;

fn width_for_toolbar(state: HostState) -> f32 {
    let area = state.area;
    area.size.width - area.covered.left - area.covered.right - ROOM_BESIDE_TOOLBAR_ON_BOTH_SIDES
}

#[derive(Debug, Default)]
pub struct ShownToolbar {
    toolbar: Option<Toolbar>,
    placement: ToolbarPlacement,
    offered: bool,
    drawn: bool,
}

/// A toolbar control as the last frame drew it: the name of its action and the state it showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawnToolbarControl {
    /// The name of its action in the action table.
    pub action_name: &'static str,
    /// It was shown on, such as bold while the selection is bold.
    pub on: bool,
    /// It could be pressed.
    pub enabled: bool,
}

impl NotebookApp {
    pub(super) fn open_toolbar(&mut self, state: HostState) {
        self.toolbar.toolbar = Some(Toolbar::new(
            &mut self.fonts,
            theme_for(state),
            state.abilities.primary_pointer,
        ));
    }

    pub(super) fn offer_toolbar(&mut self) {
        self.toolbar.offered = true;
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn offer_toolbar_for_platform_selection(&mut self) {
        if self.platform_runs_selection_gestures() {
            self.offer_toolbar();
        }
    }

    pub(super) fn withdraw_toolbar(&mut self) {
        if !self.toolbar.offered {
            return;
        }
        self.toolbar.offered = false;
        self.toolbar.placement.forget();
        if self.toolbar.drawn {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn withdraw_toolbar_for_key(&mut self, action: Action) {
        let moves_caret = matches!(
            action,
            Action::Move(_)
                | Action::Extend(_)
                | Action::MoveToNotebookEnd(_)
                | Action::SelectAll
                | Action::SplitBlock
                | Action::Delete(_)
                | Action::NewNote
        );
        if moves_caret {
            self.withdraw_toolbar();
        }
    }

    pub(super) fn withdraw_toolbar_for_scroller(&mut self, motion: ScrollerMotion) {
        if matches!(
            motion,
            ScrollerMotion::Dragging | ScrollerMotion::Decelerating
        ) {
            self.withdraw_toolbar();
        }
    }

    pub(super) fn toolbar_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        if !self.toolbar.drawn {
            return None;
        }
        let response = self.toolbar.toolbar.as_mut()?.handle_pointer(pointer);
        if response.redraw {
            self.requests.push(HostRequest::Frame);
        }
        if let Some(action) = response.action {
            return Some(self.run_action(action, time));
        }
        response.taken.then_some(EventOutcome::Handled)
    }

    pub(super) fn toolbar_contains(&self, point: Point) -> bool {
        self.toolbar.drawn
            && self
                .toolbar
                .toolbar
                .as_ref()
                .is_some_and(|toolbar| toolbar.contains(point))
    }

    pub(super) fn draw_toolbar(&mut self, state: HostState, display_list: &mut DisplayList) {
        let mut shown = std::mem::take(&mut self.toolbar);
        shown.drawn = false;
        if let (true, Some(toolbar)) = (shown.offered, shown.toolbar.as_mut()) {
            shown.drawn = self
                .place_toolbar(state, toolbar, &mut shown.placement)
                .is_some();
            if shown.drawn {
                toolbar.draw(display_list);
            }
        }
        self.toolbar = shown;
    }

    /// The toolbar the last frame drew, with where it was and each of its controls, row by row and from left to
    /// right, or `None` when it drew none.
    ///
    /// A frame holds the toolbar as shapes and glyphs, so this is how a script sees where it floated and what its
    /// controls showed.
    #[must_use]
    pub fn drawn_toolbar(&self) -> Option<(Rect, Vec<DrawnToolbarControl>)> {
        let toolbar = self
            .toolbar
            .toolbar
            .as_ref()
            .filter(|_| self.toolbar.drawn)?;
        let controls = toolbar
            .control_looks()
            .into_iter()
            .map(|(action_name, look)| DrawnToolbarControl {
                action_name,
                on: look.on,
                enabled: look.enabled,
            })
            .collect();
        Some((toolbar.rect(), controls))
    }

    /// The controls the last frame drew, the toolbar's and the new note control, each by the name of its action,
    /// with where it is.
    ///
    /// A frame holds the controls as shapes and glyphs, so this is how a script finds a control to press.
    #[must_use]
    pub fn drawn_controls(&self) -> Vec<(&'static str, Rect)> {
        let mut controls = match &self.toolbar.toolbar {
            Some(toolbar) if self.toolbar.drawn => toolbar.control_rects(),
            _ => Vec::new(),
        };
        controls.extend(self.drawn_new_note_control());
        controls
    }

    /// How far below a caret's line the toolbar reaches when it floats under it, at the toolbar's size for the app
    /// area of `state`, in whole pixels.
    pub(super) fn toolbar_reach_below_caret(&mut self, state: HostState) -> u32 {
        let Some(toolbar) = self.toolbar.toolbar.as_mut() else {
            return 0;
        };
        toolbar.arrange_within(width_for_toolbar(state));
        whole_pixels_covering(toolbar_reach_below_caret(
            state.abilities.primary_pointer,
            toolbar.size(),
        ))
    }

    pub(super) const fn toolbar_shown(&self) -> bool {
        self.toolbar.offered && self.selection.is_some()
    }

    fn place_toolbar(
        &self,
        state: HostState,
        toolbar: &mut Toolbar,
        placement: &mut ToolbarPlacement,
    ) -> Option<()> {
        let selection = self.selection?;
        let placing = self.placing_caret()?;
        let rect = self.selection_rect(selection)?;
        let area = state.area;
        toolbar.set_theme(theme_for(state));
        toolbar.arrange_within(width_for_toolbar(state));
        let block_top = |block: BlockId| self.block_top_on_screen(block);
        let comes_before =
            |one: TextPosition, other: TextPosition| placing.comes_before(one, other);
        let input = placement_input(
            state.abilities.primary_pointer,
            SelectionOnScreen {
                selection,
                rect,
                block_top: &block_top,
                comes_before: &comes_before,
            },
            ToolbarRoom {
                area: area.size,
                covered: area.covered,
                keyboard: area.keyboard,
            },
            toolbar.size(),
        );
        let top_left = placement.place(&input)?;
        toolbar.place_at(top_left);
        toolbar.show_state(self.toolbar_state(selection));
        Some(())
    }

    fn toolbar_state(&self, selection: Selection) -> ToolbarState {
        let touched = self.blocks_touched_by(selection);
        let unchecked = |kind| match kind {
            Kind::Checkbox { .. } => Kind::Checkbox { checked: false },
            other => other,
        };
        let first_kind = touched
            .first()
            .map(|note_block| unchecked(note_block.block.kind()));
        let kind = first_kind.filter(|kind| {
            touched
                .iter()
                .all(|note_block| unchecked(note_block.block.kind()) == *kind)
        });
        ToolbarState {
            formats: formats_throughout(self.library.loaded_blocks(), selection),
            kind,
            can_undo: self.library.has_step_to_undo(),
            can_redo: self.library.has_step_to_redo(),
        }
    }

    fn block_top_on_screen(&self, block: BlockId) -> Option<f32> {
        let view = self.view.as_ref()?;
        let placed = view
            .laid_out_blocks()
            .iter()
            .find(|placed| placed.block == block)?;
        let bounce = self
            .host_state
            .map_or(0, |state| self.bounced_picture(state).bounce);
        let below_top = i64::try_from(placed.block_top).ok()?
            - i64::try_from(view.viewport_offset()).ok()?
            - i64::from(bounce);
        Some(pixels_from_whole(i32::try_from(below_top).ok()?))
    }

    fn caret_rect_on_screen(&self, position: TextPosition) -> Option<Rect> {
        let block_top = self.block_top_on_screen(position.block)?;
        let rect = self
            .layouts
            .get(&position.block)?
            .caret_rect(position.offset.get());
        let text_left = f32::from(crate::environment::picture(self.host_state?).text_left);
        Some(Rect::new(
            Point::new(rect.origin.x + text_left, rect.origin.y + block_top),
            rect.size,
        ))
    }

    fn selection_rect(&self, selection: Selection) -> Option<Rect> {
        let placing = self.placing_caret()?;
        let (start, end) = if placing.comes_before(selection.head, selection.anchor) {
            (selection.head, selection.anchor)
        } else {
            (selection.anchor, selection.head)
        };
        let start = self.caret_rect_on_screen(start)?;
        let end = self.caret_rect_on_screen(end)?;
        let bottom = end.origin.y + end.size.height;
        if (start.origin.y - end.origin.y).abs() < 0.5 {
            let right = (end.origin.x + end.size.width).max(start.origin.x + start.size.width);
            return Some(Rect::new(
                start.origin,
                Size::new(right - start.origin.x, bottom - start.origin.y),
            ));
        }
        let picture = crate::environment::picture(self.host_state?);
        Some(Rect::new(
            Point::new(f32::from(picture.text_left), start.origin.y),
            Size::new(f32::from(picture.text_width), bottom - start.origin.y),
        ))
    }
}

pub(super) const fn theme_for(state: HostState) -> Theme {
    match state.preferences.appearance {
        Appearance::Light => Theme::LIGHT,
        Appearance::Dark => Theme::DARK,
    }
}
