use std::collections::HashSet;

use host_contract::{PointerEvent, PointerId, PointerPhase};

/// The presses that are down, which a menu of the platform's takes from the app as it opens, and those it took whose
/// ends the app is not told of.
#[derive(Clone, Debug, Default)]
pub struct PressesUnderMenus {
    down: Vec<PointerEvent>,
    taken: HashSet<PointerId>,
}

impl PressesUnderMenus {
    /// Follows a pointer's event on its way to the app, and says whether it goes no further, as the end of a press a
    /// menu took.
    pub fn follow_and_say_if_taken(&mut self, pointer: &PointerEvent) -> bool {
        let ends = matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel);
        if !ends && pointer.phase != PointerPhase::Down {
            return false;
        }
        self.down.retain(|press| press.pointer != pointer.pointer);
        let was_taken = self.taken.remove(&pointer.pointer);
        if !ends {
            self.down.push(*pointer);
        }
        ends && was_taken
    }

    /// Notes that an open menu took this press, which the app never hears of. The test host says so itself,
    /// where a real platform's menu keeps such a press in a loop of its own.
    pub fn take_press(&mut self, pointer: PointerId) {
        self.taken.insert(pointer);
    }

    /// Gives the opening menu every press that is down, and answers with the end the app is told of for each.
    #[must_use]
    pub fn taken_by_opening_menu(&mut self) -> Vec<PointerEvent> {
        let presses = std::mem::take(&mut self.down);
        self.taken.extend(presses.iter().map(|press| press.pointer));
        presses
            .into_iter()
            .map(|press| PointerEvent {
                phase: PointerPhase::Cancel,
                button: None,
                ..press
            })
            .collect()
    }
}
