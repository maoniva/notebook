mod content_view;
mod controller;
mod core;
mod inspection;
mod positions;
mod reference;
mod strings;
mod tokenizer;

use std::cell::OnceCell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{NSDictionary, NSObject, NSObjectProtocol, NSString};
use objc2_ui_kit::{
    UIApplication, UIApplicationDelegate, UIResponder, UIScene, UISceneConnectionOptions, UISceneDelegate,
    UISceneSession, UIWindow, UIWindowScene, UIWindowSceneDelegate,
};

use crate::controller::EditorViewController;
use crate::reference::ReferenceViewController;

define_class!(
    #[unsafe(super(UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NBAppDelegate"]
    struct AppDelegate;

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl UIApplicationDelegate for AppDelegate {
        #[unsafe(method(application:didFinishLaunchingWithOptions:))]
        fn did_finish_launching(&self, _application: &UIApplication, _options: Option<&NSDictionary<NSString, AnyObject>>) -> bool {
            true
        }
    }
);

#[derive(Default)]
struct SceneIvars {
    window: OnceCell<Retained<UIWindow>>,
}

define_class!(
    #[unsafe(super(UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NBSceneDelegate"]
    #[ivars = SceneIvars]
    struct SceneDelegate;

    impl SceneDelegate {
        #[unsafe(method_id(init))]
        fn init(this: objc2::rc::Allocated<Self>) -> Retained<Self> {
            let this = this.set_ivars(SceneIvars::default());
            unsafe { msg_send![super(this), init] }
        }
    }

    unsafe impl NSObjectProtocol for SceneDelegate {}

    unsafe impl UISceneDelegate for SceneDelegate {
        #[unsafe(method(scene:willConnectToSession:options:))]
        fn will_connect(&self, scene: &UIScene, _session: &UISceneSession, _options: &UISceneConnectionOptions) {
            let mtm = self.mtm();
            let Some(window_scene) = scene.downcast_ref::<UIWindowScene>() else { return };
            let window = UIWindow::initWithWindowScene(UIWindow::alloc(mtm), window_scene);
            let reference = std::env::var("NB_REFERENCE").as_deref() == Ok("textview");
            if reference {
                window.setRootViewController(Some(&ReferenceViewController::new(mtm)));
            } else {
                window.setRootViewController(Some(&EditorViewController::new(mtm)));
            }
            window.makeKeyAndVisible();
            let _ = self.ivars().window.set(window);
        }
    }

    unsafe impl UIWindowSceneDelegate for SceneDelegate {}
);

fn main() {
    let mtm = MainThreadMarker::new().expect("main runs on the main thread");
    let _ = (AppDelegate::class(), SceneDelegate::class());
    UIApplication::main(None, Some(&NSString::from_str("NBAppDelegate")), mtm);
}
