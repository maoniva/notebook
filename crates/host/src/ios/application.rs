use std::cell::{OnceCell, RefCell};
use std::time::Instant;

use host_contract::{App, Lifecycle};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::AnyObject;
use objc2::{ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSDictionary, NSObject, NSObjectProtocol, NSString};
use objc2_ui_kit::{
    UIApplication, UIApplicationDelegate, UIApplicationLaunchOptionsKey, UIResponder, UIScene,
    UISceneConnectionOptions, UISceneDelegate, UISceneSession, UIViewController, UIWindow,
    UIWindowScene, UIWindowSceneDelegate,
};

use super::IosOptions;
use super::scroll_view::{HostScrollView, Launch};
use crate::frame_log::FrameLog;

const APP_DELEGATE_CLASS: &str = "NotebookRustAppDelegate";

thread_local! {
    static WAITING_LAUNCH: RefCell<Option<Launch>> = const { RefCell::new(None) };
}

pub fn run(app: Box<dyn App>, options: IosOptions) -> ! {
    let started = Instant::now();
    let mtm = MainThreadMarker::new().expect("the iOS host is run on the main thread");
    let frame_log = options.frame_log.map(FrameLog::new);
    if let Some(frame_log) = &frame_log {
        frame_log.program_started();
        frame_log.app_made(started);
    }
    WAITING_LAUNCH.with(|waiting| {
        waiting.replace(Some(Launch {
            app,
            started,
            frame_log,
        }));
    });
    let _ = (AppDelegate::class(), SceneDelegate::class());
    UIApplication::main(None, Some(&NSString::from_str(APP_DELEGATE_CLASS)), mtm)
}

define_class!(
    #[unsafe(super(UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NotebookRustAppDelegate"]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl UIApplicationDelegate for AppDelegate {
        #[unsafe(method(application:didFinishLaunchingWithOptions:))]
        fn did_finish_launching(
            &self,
            _application: &UIApplication,
            _options: Option<&NSDictionary<UIApplicationLaunchOptionsKey, AnyObject>>,
        ) -> bool {
            note_launched();
            true
        }
    }
);

#[derive(Default)]
struct SceneIvars {
    window: OnceCell<Retained<UIWindow>>,
    scroll_view: OnceCell<Retained<HostScrollView>>,
}

define_class!(
    #[unsafe(super(UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NotebookRustSceneDelegate"]
    #[ivars = SceneIvars]
    struct SceneDelegate;

    impl SceneDelegate {
        #[unsafe(method_id(init))]
        fn init(this: Allocated<Self>) -> Retained<Self> {
            let this = this.set_ivars(SceneIvars::default());
            // SAFETY: `init` is NSObject's initialiser, which takes no arguments.
            unsafe { msg_send![super(this), init] }
        }
    }

    unsafe impl NSObjectProtocol for SceneDelegate {}

    unsafe impl UISceneDelegate for SceneDelegate {
        #[unsafe(method(scene:willConnectToSession:options:))]
        fn will_connect(
            &self,
            scene: &UIScene,
            _session: &UISceneSession,
            _options: &UISceneConnectionOptions,
        ) {
            self.connect(scene);
        }

        #[unsafe(method(sceneDidEnterBackground:))]
        fn did_enter_background(&self, _scene: &UIScene) {
            self.set_lifecycle(Lifecycle::Background);
        }

        #[unsafe(method(sceneWillEnterForeground:))]
        fn will_enter_foreground(&self, _scene: &UIScene) {
            self.set_lifecycle(Lifecycle::Foreground);
        }
    }

    unsafe impl UIWindowSceneDelegate for SceneDelegate {}
);

impl SceneDelegate {
    fn connect(&self, scene: &UIScene) {
        let mtm = self.mtm();
        let Some(window_scene) = scene.downcast_ref::<UIWindowScene>() else {
            return;
        };
        let Some(launch) = WAITING_LAUNCH.with(RefCell::take) else {
            return;
        };
        let window = UIWindow::initWithWindowScene(UIWindow::alloc(mtm), window_scene);
        let (root, scroll_view) = HostScrollView::new_root(mtm, window.bounds(), launch);
        let controller = UIViewController::new(mtm);
        controller.setView(Some(&root));
        window.setRootViewController(Some(&controller));
        window.makeKeyAndVisible();
        scroll_view.note_window_opened();
        let ivars = self.ivars();
        let _ = ivars.window.set(window);
        let _ = ivars.scroll_view.set(scroll_view);
    }

    fn set_lifecycle(&self, lifecycle: Lifecycle) {
        if let Some(scroll_view) = self.ivars().scroll_view.get() {
            scroll_view.set_lifecycle(lifecycle);
        }
    }
}

fn note_launched() {
    WAITING_LAUNCH.with(|waiting| {
        if let Some(frame_log) = waiting
            .borrow()
            .as_ref()
            .and_then(|launch| launch.frame_log.as_ref())
        {
            frame_log.event_loop_made(Instant::now());
        }
    });
}
