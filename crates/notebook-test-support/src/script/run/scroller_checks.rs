use host_contract::{EventOutcome, HostRequest, ScrollerMotion, Scrolling};

use host_test::ScrollerPlace;

use super::ScriptRun;
use crate::script::steps::ScrollerMove;

impl ScriptRun {
    pub(super) fn move_scroller(
        &mut self,
        scroller_offset: f64,
        motion: ScrollerMotion,
    ) -> Result<EventOutcome, String> {
        if self.host.state().abilities.scrolling != Scrolling::HostScroller {
            return Err("only a host that owns its scroller has one to move".to_owned());
        }
        Ok(self.host.move_scroller(scroller_offset, motion))
    }

    pub(super) fn move_scroller_by(
        &mut self,
        distance: f64,
        motion: ScrollerMotion,
    ) -> Result<EventOutcome, String> {
        let place = self
            .host
            .scroller()
            .ok_or("only a host that owns its scroller and tells where it is has one to move by a distance")?;
        self.move_scroller(place.scroller_offset + distance, motion)
    }

    pub(super) fn check_scroller_at(
        &self,
        scroller_offset: f64,
        extent: f64,
    ) -> Result<(), String> {
        let expected = format!("the scroller at {scroller_offset} of {extent}");
        let place = self.host.scroller().ok_or_else(|| {
            format!("expected {expected}, but the host owns no scroller it can tell of")
        })?;
        if place
            == (ScrollerPlace {
                scroller_offset,
                extent,
            })
        {
            return Ok(());
        }
        Err(format!(
            "expected {expected}, but it is at {} of {}",
            place.scroller_offset, place.extent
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

    pub(super) fn check_scroller_moves(&mut self, expected: &[ScrollerMove]) -> Result<(), String> {
        let mut asked = Vec::new();
        self.requests.retain(|request| match *request {
            HostRequest::SetScroller {
                extent,
                scroller_offset,
                reason,
            } => {
                asked.push(ScrollerMove {
                    scroller_offset,
                    extent,
                    reason,
                });
                false
            }
            _ => true,
        });
        if asked == expected {
            return Ok(());
        }
        let said = |moves: &[ScrollerMove]| {
            if moves.is_empty() {
                "none".to_owned()
            } else {
                moves
                    .iter()
                    .map(ScrollerMove::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        };
        Err(format!(
            "expected the scroller moves {}, but the app asked for {}",
            said(expected),
            said(&asked)
        ))
    }
}
