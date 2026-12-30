use std::cell::RefCell;
use std::rc::Rc;

use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::{
    EventOutcome, HitKind, HostEvent, HostEventKind, HostRequest, HostState, HostTime, KeyEvent,
    PointerEvent, RequestId, ServiceRequest, ServiceResult, TextCommand,
};

use crate::view_tree::{DrawContext, Leaf, LeafContext};

/// What a component has the platform show over everything, as it is when the component opens.
pub struct ShownByPlatform<A> {
    /// The service that shows it, whose one reply says how it closed.
    pub service: ServiceRequest,
    /// What the component does from then until it closed for good.
    pub until_closed: UntilClosed<A>,
}

/// What a component does from having the platform show it until it closed for good.
pub struct UntilClosed<A> {
    /// The request that closes it, where its opener closes it before the person does.
    pub close: fn(RequestId) -> HostRequest,
    /// What tells the host of each text its field comes to hold whether it can be accepted, for one that may hold a
    /// field.
    pub check_field: Option<MakesFieldChecked>,
    /// What follows the reply that says how it closed.
    pub once_closed: MakesOnceClosed<A>,
}

/// What makes the request that says whether a text its field holds can be accepted. The id is that of the service that
/// had it shown.
pub type MakesFieldChecked = Box<dyn Fn(RequestId, &str) -> HostRequest>;

/// What makes, from the reply that says how it closed, what follows.
pub type MakesOnceClosed<A> = Box<dyn Fn(&ServiceResult) -> OnceClosed<A>>;

/// What follows once the platform closed what it showed.
pub struct OnceClosed<A> {
    /// The actions the component sends, in order.
    pub actions: Vec<A>,
    /// What makes the service it is shown again with, unless these actions have its opener close it first. `None`
    /// leaves it closed.
    pub shown_again_by: Option<ServiceMaker>,
}

/// What makes a service as the host is asked for it.
pub type ServiceMaker = Box<dyn FnOnce() -> ServiceRequest>;

/// Which input the kit keeps from what lies under a component while the platform shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptFromUnderIt {
    /// The pointer. Keys and the text input stay with what has them, and the platform keeps what it needs of them.
    Pointer,
    /// All of it: the pointer, keys, scrolls, text commands, the edit menu and the paste control. The host's text input
    /// stops for the focused field under it.
    AllInput,
}

enum Progress<A> {
    ToDescribe,
    ToAsk(ServiceMaker, UntilClosed<A>),
    Asked(RequestId, UntilClosed<A>),
    Closed,
}

struct OverEverything<A, D> {
    kept: KeptFromUnderIt,
    describe: D,
    progress: RefCell<Progress<A>>,
}

/// The platform version of a component that the platform shows over everything, for [`crate::adaptive::adaptive_overlay`].
///
/// It draws and describes nothing. `describe` says once, by the host's state as the overlay opens, what the platform is
/// to show. The host is then asked for it, and its reply sends the actions and may have it shown again. Until it closed
/// for good it keeps the input `kept` says from what lies under it. When its opener closes it first, it has the host
/// close it, and no late reply sends anything.
pub fn over_everything<A: 'static>(
    kept: KeptFromUnderIt,
    describe: impl Fn(&HostState) -> ShownByPlatform<A> + 'static,
) -> Rc<dyn Leaf<A>> {
    Rc::new(OverEverything {
        kept,
        describe,
        progress: RefCell::new(Progress::ToDescribe),
    })
}

impl<A, D> OverEverything<A, D> {
    fn is_open(&self) -> bool {
        !matches!(*self.progress.borrow(), Progress::Closed)
    }

    fn keeps_all_input(&self) -> bool {
        self.kept == KeptFromUnderIt::AllInput && self.is_open()
    }

    fn kept_with_all_input(&self) -> EventOutcome {
        if self.keeps_all_input() {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }

    fn check_field(&self, asked: RequestId, text: &str) -> Option<HostRequest> {
        match &*self.progress.borrow() {
            Progress::Asked(id, until_closed) if *id == asked => {
                (until_closed.check_field.as_ref()).map(|check| check(asked, text))
            }
            _ => None,
        }
    }
}

impl<A: 'static, D: Fn(&HostState) -> ShownByPlatform<A> + 'static> Leaf<A>
    for OverEverything<A, D>
{
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn follow_host(&self, state: &HostState) {
        let mut progress = self.progress.borrow_mut();
        if matches!(*progress, Progress::ToDescribe) {
            let ShownByPlatform {
                service,
                until_closed,
            } = (self.describe)(state);
            *progress = Progress::ToAsk(Box::new(move || service), until_closed);
        }
    }

    fn ask_unprompted(&self, ask: &mut dyn FnMut(ServiceRequest) -> RequestId) {
        let mut progress = self.progress.borrow_mut();
        *progress = match std::mem::replace(&mut *progress, Progress::Closed) {
            Progress::ToAsk(service, until_closed) => Progress::Asked(ask(service()), until_closed),
            as_it_was => as_it_was,
        };
    }

    fn is_modal(&self) -> bool {
        self.kept == KeptFromUnderIt::AllInput
    }

    fn pointer(&self, _: &PointerEvent, _: HostTime, _: &mut LeafContext<'_, A>) -> EventOutcome {
        if self.is_open() {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }

    fn key(&self, _: &KeyEvent, _: &mut LeafContext<'_, A>) -> EventOutcome {
        self.kept_with_all_input()
    }

    fn text_command(&self, _: TextCommand, _: &mut LeafContext<'_, A>) -> EventOutcome {
        self.kept_with_all_input()
    }

    fn platform_event(&self, event: &HostEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        if let HostEventKind::AlertTextChanged { alert, text } = &event.kind {
            if let Some(checked) = self.check_field(*alert, text) {
                context.request(checked);
            }
            return EventOutcome::Handled;
        }
        self.kept_with_all_input()
    }

    fn hit_kind(&self, _: Point) -> Option<HitKind> {
        self.keeps_all_input().then_some(HitKind::Control)
    }

    fn stops_text_input_under_it(&self) -> bool {
        self.keeps_all_input()
    }

    fn reply(&self, id: RequestId, result: &ServiceResult, context: &mut LeafContext<'_, A>) {
        let is_its_own =
            matches!(*self.progress.borrow(), Progress::Asked(asked, _) if asked == id);
        if !is_its_own {
            return;
        }
        if let Progress::Asked(_, until_closed) = self.progress.replace(Progress::Closed) {
            let OnceClosed {
                actions,
                shown_again_by,
            } = (until_closed.once_closed)(result);
            if let Some(service) = shown_again_by {
                self.progress
                    .replace(Progress::ToAsk(service, until_closed));
            }
            for action in actions {
                context.send(action);
            }
        }
    }

    fn unmount(&self, requests: &mut Vec<HostRequest>) {
        if let Progress::Asked(id, until_closed) = self.progress.replace(Progress::Closed) {
            requests.push((until_closed.close)(id));
        }
    }
}
