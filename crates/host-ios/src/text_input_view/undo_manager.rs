use host_apple::ScrollerHost;
use host_contract::{App, HostTime};
use objc2::rc::{Retained, Weak};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSObject, NSObjectProtocol, NSUndoManager};

use super::TextInputView;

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
            self.ask(ScrollerHost::can_undo).unwrap_or(false)
        }

        #[unsafe(method(canRedo))]
        fn can_redo(&self) -> bool {
            self.ask(ScrollerHost::can_redo).unwrap_or(false)
        }

        #[unsafe(method(undo))]
        fn undo(&self) {
            self.note_call("undo");
            self.ask(ScrollerHost::undo);
        }

        #[unsafe(method(redo))]
        fn redo(&self) {
            self.note_call("redo");
            self.ask(ScrollerHost::redo);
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

    fn note_call(&self, call: &str) {
        if let Some(scroll_view) = self
            .ivars()
            .load()
            .and_then(|view| view.ivars().scroll_view.load())
        {
            scroll_view.note_happening("undo manager called", call);
        }
    }

    fn ask<R>(
        &self,
        call: impl FnOnce(&mut ScrollerHost<Box<dyn App>>, HostTime) -> R,
    ) -> Option<R> {
        let view = self.ivars().load()?;
        view.ivars().scroll_view.load()?.with_host(call)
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
