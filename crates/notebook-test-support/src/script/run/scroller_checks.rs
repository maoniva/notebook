use geometry::Point;
use host_contract::{
    EventOutcome, HostRequest, Modifiers, PointerKind, ScrollBar, ScrollDelta, ScrollEvent,
    ScrollPhase, Scroller, Scrolling,
};

use super::ScriptRun;
use crate::script::scroller_steps::{AskedMove, ScrollerStep, ScrollerTarget};

impl ScriptRun {
    pub(super) fn scroll(
        &mut self,
        delta: ScrollDelta,
        phase: ScrollPhase,
        at: Option<Point>,
    ) -> Result<EventOutcome, String> {
        let state = self.host.state();
        let middle = Point::new(state.area.size.width / 2.0, state.area.size.height / 2.0);
        let scroll = ScrollEvent {
            delta,
            phase,
            position: at.unwrap_or(middle),
            modifiers: Modifiers::NONE,
        };
        if state.abilities.scrolling == Scrolling::HostScroller {
            if phase != ScrollPhase::Wheel && state.abilities.primary_pointer == PointerKind::Finger
            {
                return Err(
                    "a host whose pointer is a finger has no trackpad; pan a finger instead"
                        .to_owned(),
                );
            }
            return self.host.turn_platform_wheel(scroll);
        }
        Ok(self.host.send_scroll(scroll))
    }

    pub(super) fn take_scroller_step(&mut self, step: &ScrollerStep) -> Result<(), String> {
        match step {
            ScrollerStep::Move { name, to, motion } => {
                let outcome = self.move_scroller(name, *to, *motion)?;
                self.last_outcome = Some(outcome);
                Ok(())
            }
            ScrollerStep::ExpectAt {
                name,
                offset,
                extent,
            } => self.check_scroller_at(name, *offset, *extent),
            ScrollerStep::ExpectMoves { name, moves } => self.check_scroller_moves(name, moves),
            ScrollerStep::ExpectRegion { name, region } => {
                let scroller = self.live_scroller(name)?;
                if scroller.region == *region {
                    return Ok(());
                }
                Err(format!(
                    "expected the scroller {name:?} over {region:?}, but it is over {:?}",
                    scroller.region
                ))
            }
            ScrollerStep::ExpectScrollBar { name, shown } => self.check_scroll_bar(name, *shown),
            ScrollerStep::ExpectNone(name) => self.live_scroller(name).map_or(Ok(()), |scroller| {
                Err(format!(
                    "expected no scroller {name:?}, but one lives over {:?}",
                    scroller.region
                ))
            }),
        }
    }

    fn check_scroll_bar(&self, name: &str, expected_shown: bool) -> Result<(), String> {
        let shown = self.live_scroller(name)?.scroll_bar == ScrollBar::Shown;
        if shown == expected_shown {
            return Ok(());
        }
        let said = |shown: bool| {
            if shown {
                "a scroll bar"
            } else {
                "no scroll bar"
            }
        };
        Err(format!(
            "expected the scroller {name:?} to show {}, but it shows {}",
            said(expected_shown),
            if shown { "one" } else { "none" }
        ))
    }

    fn live_scroller(&self, name: &str) -> Result<Scroller, String> {
        self.host
            .scrollers()
            .into_iter()
            .find(|scroller| scroller.name.0 == name)
            .ok_or_else(|| format!("no scroller named {name:?} lives on the host"))
    }

    fn move_scroller(
        &mut self,
        name: &str,
        to: ScrollerTarget,
        motion: host_contract::ScrollerMotion,
    ) -> Result<EventOutcome, String> {
        if self.host.state().abilities.scrolling != Scrolling::HostScroller {
            return Err("only a host that owns its scrollers has one to move".to_owned());
        }
        let scroller = self.live_scroller(name)?;
        let offset = match to {
            ScrollerTarget::To(offset) => offset,
            ScrollerTarget::By(distance) => scroller.scroller_offset + distance,
        };
        Ok(self.host.move_scroller(scroller.name, offset, motion))
    }

    fn check_scroller_at(
        &self,
        name: &str,
        scroller_offset: f64,
        extent: f64,
    ) -> Result<(), String> {
        let scroller = self.live_scroller(name)?;
        if (scroller.scroller_offset, scroller.extent) == (scroller_offset, extent) {
            return Ok(());
        }
        Err(format!(
            "expected the scroller {name:?} at {scroller_offset} of {extent}, but it is at {} of {}",
            scroller.scroller_offset, scroller.extent
        ))
    }

    pub(super) fn check_bounce(&self, expected: i32) -> Result<(), String> {
        let drawn = self.host.app().drawn_bounce();
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected the last frame drawn {expected} pixels past an end, but it was drawn {drawn}"
        ))
    }

    fn check_scroller_moves(&mut self, name: &str, expected: &[AskedMove]) -> Result<(), String> {
        let mut asked = Vec::new();
        self.requests.retain(|request| match request {
            HostRequest::SetScroller(scroller) if scroller.name.0 == name => {
                asked.push(AskedMove {
                    scroller_offset: scroller.scroller_offset,
                    extent: scroller.extent,
                    moved: scroller.moved,
                });
                false
            }
            _ => true,
        });
        if asked == expected {
            return Ok(());
        }
        let said = |moves: &[AskedMove]| {
            if moves.is_empty() {
                "none".to_owned()
            } else {
                moves
                    .iter()
                    .map(AskedMove::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        };
        Err(format!(
            "expected the moves of the scroller {name:?} {}, but the app asked for {}",
            said(expected),
            said(&asked)
        ))
    }
}
