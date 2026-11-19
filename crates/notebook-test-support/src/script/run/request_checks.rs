use host_contract::HostRequest;

use super::ScriptRun;
use crate::script::steps::ScrollerMove;

impl ScriptRun {
    pub(super) fn check_scroller_moves(&mut self, expected: &[ScrollerMove]) -> Result<(), String> {
        let mut asked = Vec::new();
        self.requests.retain(|request| match *request {
            HostRequest::SetScroller {
                extent,
                offset,
                reason,
            } => {
                asked.push(ScrollerMove {
                    offset,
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
