use host_apple::ScrollerHost;
use host_contract::{App, HostTime};
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSObject, NSObjectProtocol, NSUndoManager};

use super::TextInputView;
use crate::scroll_view::HostScrollView;

define_class!(
    #[unsafe(super(NSUndoManager, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostAppUndoManager"]
    #[ivars = Weak<TextInputView>]
    #[derive(Debug)]
    pub struct AppUndoManager;

    impl AppUndoManager {
        #[unsafe(method(canUndo))]
        fn can_undo(&self) -> bool {
            self.with_host(ScrollerHost::can_undo).unwrap_or(false)
        }

        #[unsafe(method(canRedo))]
        fn can_redo(&self) -> bool {
            self.with_host(ScrollerHost::can_redo).unwrap_or(false)
        }

        #[unsafe(method(undo))]
        fn undo(&self) {
            self.note_call("undo");
            self.with_host(ScrollerHost::undo);
        }

        #[unsafe(method(redo))]
        fn redo(&self) {
            self.note_call("redo");
            self.with_host(ScrollerHost::redo);
        }
    }

    unsafe impl NSObjectProtocol for AppUndoManager {}
);

impl AppUndoManager {
    fn new(mtm: MainThreadMarker, view: &TextInputView) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Weak::from(view));
        // SAFETY: `init` is NSUndoManager's initialiser, which takes no arguments.
        let manager: Retained<Self> = unsafe { msg_send![super(this), init] };
        manager.disableUndoRegistration();
        manager
    }

    fn scroll_view(&self) -> Option<Retained<HostScrollView>> {
        self.ivars().load()?.ivars().scroll_view.load()
    }

    fn note_call(&self, call: &str) {
        if let Some(scroll_view) = self.scroll_view() {
            scroll_view.note_happening("undo manager called", call);
        }
    }

    fn with_host<R>(
        &self,
        call: impl FnOnce(&mut ScrollerHost<Box<dyn App>>, HostTime) -> R,
    ) -> Option<R> {
        self.scroll_view()?.with_host(call)
    }
}

impl TextInputView {
    pub(super) fn app_undo_manager(&self) -> Retained<NSUndoManager> {
        let manager = self
            .ivars()
            .undo_manager
            .get_or_init(|| AppUndoManager::new(self.mtm(), self));
        Retained::into_super(manager.clone())
    }
}
