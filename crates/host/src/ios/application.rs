use std::cell::{OnceCell, RefCell};
use std::time::Instant;

use drawing_vello::RendererPreparation;
use host_contract::{App, Lifecycle};
use objc2::rc::{Allocated, Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSDictionary, NSObject, NSObjectProtocol, NSString};
use objc2_ui_kit::{
    UIApplication, UIApplicationDelegate, UIApplicationLaunchOptionsKey, UIResponder, UIScene,
    UISceneConnectionOptions, UISceneDelegate, UISceneSession, UIView, UIViewController, UIWindow,
    UIWindowScene, UIWindowSceneDelegate,
};

use super::IosOptions;
use super::frame_drawing::note_unavailable;
use super::scenario_hooks::{self, HookTarget};
use super::scroll_view::{HostScrollView, Launch, Timing};
use super::text_view_reference::reference_root;
use crate::frame_log::FrameLog;

const APP_DELEGATE_CLASS: &str = "HostAppDelegate";

thread_local! {
    static WAITING_LAUNCH: RefCell<Option<WaitingLaunch>> = const { RefCell::new(None) };
}

struct WaitingLaunch {
    launch: Launch,
    renderer_preparation: RendererPreparation,
}

/// Runs `app` until the platform ends the process. The graphics card is made ready on a thread of its own from the
/// start, while UIKit launches, and the scene's view draws with it once both are ready.
pub fn run(app: Box<dyn App>, options: IosOptions) -> ! {
    let started = Instant::now();
    let renderer_preparation = RendererPreparation::start();
    let mtm = MainThreadMarker::new().expect("the iOS host is run on the main thread");
    let frame_log = options.frame_log.map(FrameLog::new);
    scenario_hooks::keep_scenario(options.scenario);
    if let Some(frame_log) = &frame_log {
        frame_log.program_started();
        frame_log.app_made(started);
    }
    WAITING_LAUNCH.with(|waiting| {
        waiting.replace(Some(WaitingLaunch {
            launch: Launch {
                app,
                timing: Timing { started, frame_log },
            },
            renderer_preparation,
        }));
    });
    let _ = (AppDelegate::class(), SceneDelegate::class());
    UIApplication::main(None, Some(&NSString::from_str(APP_DELEGATE_CLASS)), mtm)
}

define_class!(
    #[unsafe(super(UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostAppDelegate"]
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
    #[name = "HostSceneDelegate"]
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
        let Some(waiting) = WAITING_LAUNCH.with(RefCell::take) else {
            return;
        };
        let window = UIWindow::initWithWindowScene(UIWindow::alloc(mtm), window_scene);
        let (root, scroll_view) = scene_root(mtm, window.bounds(), waiting.launch);
        if let Some(scroll_view) = &scroll_view {
            match waiting.renderer_preparation.finish() {
                Ok(renderer) => scroll_view.use_renderer(renderer),
                Err(unavailable) => scroll_view.with_frame_log(|frame_log| {
                    note_unavailable(&unavailable.to_string(), frame_log);
                }),
            }
        }
        let controller = UIViewController::new(mtm);
        controller.setView(Some(&root));
        window.setRootViewController(Some(&controller));
        window.makeKeyAndVisible();
        let ivars = self.ivars();
        let _ = ivars.window.set(window);
        if let Some(scroll_view) = scroll_view {
            scroll_view.note_window_opened();
            let _ = ivars.scroll_view.set(scroll_view);
        }
    }

    fn set_lifecycle(&self, lifecycle: Lifecycle) {
        if let Some(scroll_view) = self.ivars().scroll_view.get() {
            scroll_view.set_lifecycle(lifecycle);
        }
    }
}

fn scene_root(
    mtm: MainThreadMarker,
    frame: CGRect,
    launch: Launch,
) -> (Retained<UIView>, Option<Retained<HostScrollView>>) {
    let scenario = scenario_hooks::kept_scenario();
    if let Some(text) = scenario
        .as_ref()
        .and_then(|scenario| scenario.text_view_reference.as_deref())
    {
        let above_keyboard = scenario
            .as_ref()
            .is_some_and(|scenario| scenario.text_view_reference_above_keyboard);
        let (root, text_view) = reference_root(mtm, frame, text, above_keyboard);
        scenario_hooks::listen(HookTarget::Reference(Weak::from(&*text_view)));
        return (root, None);
    }
    let (root, scroll_view) = HostScrollView::new_root(mtm, frame, launch);
    if scenario.is_some() {
        scenario_hooks::listen(HookTarget::App(Weak::from(&*scroll_view)));
    }
    (root, Some(scroll_view))
}

fn note_launched() {
    WAITING_LAUNCH.with(|waiting| {
        if let Some(frame_log) = waiting
            .borrow()
            .as_ref()
            .and_then(|waiting| waiting.launch.timing.frame_log.as_ref())
        {
            frame_log.event_loop_made(Instant::now());
        }
    });
}
