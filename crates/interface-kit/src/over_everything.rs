use std::cell::RefCell;
use std::rc::Rc;

use drawing::DisplayList;
use geometry::Size;
use host_contract::{
    EventOutcome, HostRequest, HostState, HostTime, PointerEvent, RequestId, ServiceRequest,
    ServiceResult,
};

use crate::view_tree::{DrawContext, Leaf, LeafContext};

/// What gives the actions a component sends for the reply that says how it closed.
pub type ActionsOnceClosed<A> = Box<dyn Fn(&ServiceResult) -> Vec<A>>;

/// What a component has the platform show over everything, as it is when the component opens.
pub struct ShownByPlatform<A> {
    /// The service that shows it, whose one reply says how it closed.
    pub service: ServiceRequest,
    /// The request that closes it, where its opener closes it before the person does.
    pub close: fn(RequestId) -> HostRequest,
    /// The actions its component sends for the reply, in order.
    pub actions_once_closed: ActionsOnceClosed<A>,
}

enum Progress<A> {
    ToDescribe,
    ToAsk(ShownByPlatform<A>),
    Asked {
        id: RequestId,
        close: fn(RequestId) -> HostRequest,
        actions_once_closed: ActionsOnceClosed<A>,
    },
    Closed,
}

struct OverEverything<A, D> {
    describe: D,
    progress: RefCell<Progress<A>>,
}

/// The platform version of a component that the platform shows over everything, for [`crate::adaptive::adaptive_overlay`].
///
/// It draws and describes nothing. `describe` says once, by the host's state as the overlay opens, what the platform is
/// to show. The host is then asked for it, and its reply sends the actions. Until then it keeps the pointer from what
/// lies under it. When its opener closes it first, it has the host close it, and no late reply sends anything.
pub fn over_everything<A: 'static>(
    describe: impl Fn(&HostState) -> ShownByPlatform<A> + 'static,
) -> Rc<dyn Leaf<A>> {
    Rc::new(OverEverything {
        describe,
        progress: RefCell::new(Progress::ToDescribe),
    })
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
            *progress = Progress::ToAsk((self.describe)(state));
        }
    }

    fn ask_unprompted(&self, ask: &mut dyn FnMut(ServiceRequest) -> RequestId) {
        let mut progress = self.progress.borrow_mut();
        *progress = match std::mem::replace(&mut *progress, Progress::Closed) {
            Progress::ToAsk(ShownByPlatform {
                service,
                close,
                actions_once_closed,
            }) => Progress::Asked {
                id: ask(service),
                close,
                actions_once_closed,
            },
            as_it_was => as_it_was,
        };
    }

    fn pointer(&self, _: &PointerEvent, _: HostTime, _: &mut LeafContext<'_, A>) -> EventOutcome {
        match *self.progress.borrow() {
            Progress::Closed => EventOutcome::Ignored,
            _ => EventOutcome::Handled,
        }
    }

    fn reply(&self, id: RequestId, result: &ServiceResult, context: &mut LeafContext<'_, A>) {
        let is_its_own =
            matches!(*self.progress.borrow(), Progress::Asked { id: asked, .. } if asked == id);
        if !is_its_own {
            return;
        }
        if let Progress::Asked {
            actions_once_closed,
            ..
        } = self.progress.replace(Progress::Closed)
        {
            for action in actions_once_closed(result) {
                context.send(action);
            }
        }
    }

    fn unmount(&self, requests: &mut Vec<HostRequest>) {
        if let Progress::Asked { id, close, .. } = self.progress.replace(Progress::Closed) {
            requests.push(close(id));
        }
    }
}
