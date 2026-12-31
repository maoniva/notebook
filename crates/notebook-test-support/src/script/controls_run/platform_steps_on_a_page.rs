use geometry::Point;
use host_contract::{
    AppArea, EventOutcome, Modifiers, ScrollDelta, ScrollEvent, ScrollPhase, Scrolling, TextCommand,
};

use super::{ControlsRun, not_on_a_page};
use crate::script::paste_control_steps::press_platform_paste_control;
use crate::script::scroller_steps::{
    ScrollerStep, check_host_owns_scrollers, check_scroller_at, live_scroller,
};
use crate::script::segmented_control_steps::choose_platform_segment;
use crate::script::toolbar_steps::ToolbarStep;

impl ControlsRun {
    pub(super) fn take_platform_step(&mut self, step: &ToolbarStep) -> Result<(), String> {
        let area = self.host.state().area;
        let outcome = if let Some(area_after) = step.app_area_after(area) {
            self.set_app_area(area_after)
        } else if *step == ToolbarStep::PlatformSendsSelectAll {
            self.host.send_text_command(TextCommand::SelectAll)
        } else if let ToolbarStep::PlatformSelects(selection) = *step {
            self.with_text_input()?;
            self.host.set_selection(selection);
            EventOutcome::Handled
        } else if *step == ToolbarStep::PlatformEndsTextInput {
            self.host.send_text_input_ended()
        } else if let ToolbarStep::PressPlatformPasteControl(slots_in) = *step {
            press_platform_paste_control(&mut self.host, slots_in)?
        } else if let ToolbarStep::ChoosePlatformSegment(choice) = step {
            choose_platform_segment(&mut self.host, choice)?
        } else {
            return Err(not_on_a_page());
        };
        self.last_outcome = Some(outcome);
        Ok(())
    }

    pub(super) fn scroll(&mut self, delta: ScrollDelta, at: Option<Point>) -> EventOutcome {
        let state = self.host.state();
        let middle = Point::new(state.area.size.width / 2.0, state.area.size.height / 2.0);
        let scroll = ScrollEvent {
            delta,
            phase: ScrollPhase::Wheel,
            position: at.unwrap_or(middle),
            modifiers: Modifiers::NONE,
        };
        if state.abilities.scrolling == Scrolling::HostScroller {
            self.host.turn_platform_wheel(scroll)
        } else {
            self.host.send_scroll(scroll)
        }
    }

    pub(super) fn take_scroller_step(&mut self, step: &ScrollerStep) -> Result<(), String> {
        let live = |name: &str| live_scroller(self.host.scrollers().iter().copied(), name);
        match step {
            ScrollerStep::Move { name, to, motion } => {
                check_host_owns_scrollers(self.host.state().abilities.scrolling)?;
                let scroller = live(name)?;
                let offset = to.offset_moved_from(scroller.scroller_offset);
                self.last_outcome = Some(self.host.move_scroller(scroller.name, offset, *motion));
                Ok(())
            }
            ScrollerStep::ExpectAt {
                name,
                offset,
                extent,
            } => check_scroller_at(&live(name)?, *offset, *extent),
            _ => Err(not_on_a_page()),
        }
    }

    pub(super) fn set_app_area(&mut self, area: AppArea) -> EventOutcome {
        let mut state = self.host.state().clone();
        state.area = area;
        self.host.set_state(state)
    }
}
