use std::collections::VecDeque;

use host_contract::RequestId;

#[derive(Debug)]
pub(super) struct ShownInTurn<T> {
    waiting: VecDeque<(RequestId, T)>,
    open: Option<RequestId>,
    close_open: bool,
    app_closed_open: bool,
}

impl<T> Default for ShownInTurn<T> {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            open: None,
            close_open: false,
            app_closed_open: false,
        }
    }
}

impl<T> ShownInTurn<T> {
    pub(super) fn wait_to_open(&mut self, id: RequestId, shown: T) {
        self.waiting.push_back((id, shown));
    }

    pub(super) fn close_and_say_if_it_still_waited(&mut self, id: RequestId) -> bool {
        let closes_open = self.open == Some(id);
        self.close_open |= closes_open;
        self.app_closed_open |= closes_open;
        let waiting_before = self.waiting.len();
        self.waiting.retain(|(waiting, _)| *waiting != id);
        self.waiting.len() < waiting_before
    }

    pub(super) fn next_to_open(&self) -> Option<&(RequestId, T)> {
        self.waiting.front().filter(|_| self.open.is_none())
    }

    pub(super) fn open_next(&mut self) -> Option<T> {
        if self.open.is_some() {
            return None;
        }
        let (id, shown) = self.waiting.pop_front()?;
        self.open = Some(id);
        self.close_open = false;
        self.app_closed_open = false;
        Some(shown)
    }

    pub(super) const fn open(&self) -> Option<RequestId> {
        self.open
    }

    pub(super) const fn app_closed_open(&self) -> bool {
        self.app_closed_open
    }

    pub(super) const fn take_open_to_close(&mut self) -> bool {
        std::mem::replace(&mut self.close_open, false)
    }

    pub(super) const fn take_closed(&mut self) -> Option<RequestId> {
        self.close_open = false;
        self.open.take()
    }

    pub(super) fn waits_or_is_open(&self) -> bool {
        self.open.is_some() || !self.waiting.is_empty()
    }
}
