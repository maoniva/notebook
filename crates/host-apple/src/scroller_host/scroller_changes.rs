use host_contract::{App, Scroller, ScrollerMove, ScrollerName};

use super::{ScrollerChange, ScrollerHost, ScrollerPlace};

impl<A: App> ScrollerHost<A> {
    pub(super) fn keep_scroller_change(&mut self, scroller: Scroller) {
        let pending = self
            .scroller_changes
            .iter_mut()
            .find_map(|change| match change {
                ScrollerChange::Set {
                    scroller: kept,
                    offset_moved,
                } if kept.name == scroller.name => Some((kept, offset_moved)),
                _ => None,
            });
        let known = self
            .scrollers
            .iter_mut()
            .find(|known| known.name == scroller.name);
        let applied = known.map(|known| {
            known.set = scroller;
            known.scroller_offset
        });
        let moved = |jumped_before: bool| {
            if jumped_before || scroller.moved != ScrollerMove::KeepMotion {
                ScrollerMove::Jump
            } else {
                ScrollerMove::KeepMotion
            }
        };
        if let Some((kept, offset_moved)) = pending {
            let offset_before = if *offset_moved {
                Some(kept.scroller_offset)
            } else {
                applied
            };
            *offset_moved |= offset_before
                .is_none_or(|before| before.total_cmp(&scroller.scroller_offset).is_ne());
            *kept = Scroller {
                moved: moved(kept.moved == ScrollerMove::Jump),
                ..scroller
            };
            return;
        }
        if applied.is_none() {
            self.scrollers.push(ScrollerPlace {
                name: scroller.name,
                set: scroller,
                scroller_offset: scroller.scroller_offset,
                motion: None,
            });
        }
        self.scroller_changes.push(ScrollerChange::Set {
            scroller: Scroller {
                moved: moved(false),
                ..scroller
            },
            offset_moved: applied
                .is_none_or(|before| before.total_cmp(&scroller.scroller_offset).is_ne()),
        });
    }

    pub(super) fn keep_scroller_removal(&mut self, name: ScrollerName) {
        self.scrollers.retain(|known| known.name != name);
        self.scroller_changes.retain(|change| {
            !matches!(change, ScrollerChange::Set { scroller, .. } if scroller.name == name)
        });
        self.scroller_changes.push(ScrollerChange::Removed(name));
    }
}
