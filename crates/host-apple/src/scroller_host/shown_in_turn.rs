use std::collections::VecDeque;

use host_contract::RequestId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CloseByApp {
    NotAsked,
    Asked,
    TakenByHost,
}

#[derive(Debug)]
struct Open {
    id: RequestId,
    close_by_app: CloseByApp,
}

#[derive(Debug)]
pub(super) struct ShownInTurn<T> {
    waiting: VecDeque<(RequestId, T)>,
    open: Option<Open>,
}

impl<T> Default for ShownInTurn<T> {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            open: None,
        }
    }
}

impl<T> ShownInTurn<T> {
    pub(super) fn wait_to_open(&mut self, id: RequestId, shown: T) {
        self.waiting.push_back((id, shown));
    }

    pub(super) fn close_and_say_if_it_still_waited(&mut self, id: RequestId) -> bool {
        if let Some(open) = self.open.as_mut().filter(|open| open.id == id) {
            open.close_by_app = CloseByApp::Asked;
        }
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
        self.open = Some(Open {
            id,
            close_by_app: CloseByApp::NotAsked,
        });
        Some(shown)
    }

    pub(super) fn open(&self) -> Option<RequestId> {
        self.open.as_ref().map(|open| open.id)
    }

    pub(super) fn app_asked_to_close_open(&self) -> bool {
        (self.open.as_ref()).is_some_and(|open| open.close_by_app != CloseByApp::NotAsked)
    }

    pub(super) fn take_open_to_close(&mut self) -> bool {
        if let Some(open) = &mut self.open
            && open.close_by_app == CloseByApp::Asked
        {
            open.close_by_app = CloseByApp::TakenByHost;
            true
        } else {
            false
        }
    }

    pub(super) fn take_closed(&mut self) -> Option<RequestId> {
        self.open.take().map(|open| open.id)
    }

    pub(super) fn waits_or_is_open(&self) -> bool {
        self.open.is_some() || !self.waiting.is_empty()
    }
}
