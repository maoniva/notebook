use std::collections::VecDeque;

use host_contract::RequestId;

#[derive(Debug)]
pub(super) struct ShownInTurn<T> {
    asked_for: VecDeque<(RequestId, T)>,
    opened: Option<RequestId>,
    to_close: Vec<RequestId>,
}

impl<T> Default for ShownInTurn<T> {
    fn default() -> Self {
        Self {
            asked_for: VecDeque::new(),
            opened: None,
            to_close: Vec::new(),
        }
    }
}

impl<T> ShownInTurn<T> {
    pub(super) fn keep(&mut self, id: RequestId, shown: T) {
        self.asked_for.push_back((id, shown));
    }

    pub(super) fn keep_to_close(&mut self, id: RequestId) {
        self.to_close.push(id);
    }

    pub(super) fn next_to_close(&mut self) -> Option<RequestId> {
        self.to_close.pop()
    }

    pub(super) fn stays_open(&self) -> bool {
        self.now_open()
            .is_some_and(|(id, _)| !self.to_close.contains(&id))
    }

    pub(super) fn forget(&mut self, id: RequestId) {
        self.asked_for.retain(|(asked, _)| *asked != id);
    }

    pub(super) fn now_open(&self) -> Option<(RequestId, &T)> {
        self.asked_for
            .front()
            .map(|(id, shown)| (*id, shown))
            .filter(|(id, _)| self.opened == Some(*id))
    }

    pub(super) fn now_open_mut(&mut self) -> Option<(RequestId, &mut T)> {
        let opened = self.opened;
        self.asked_for
            .front_mut()
            .map(|(id, shown)| (*id, shown))
            .filter(|(id, _)| opened == Some(*id))
    }

    pub(super) fn open_next(&mut self) -> bool {
        let next = self.asked_for.front().map(|(id, _)| *id);
        let opens = next.is_some() && next != self.opened;
        if opens {
            self.opened = next;
        }
        opens
    }
}
