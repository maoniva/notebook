//! The iPhone's text input scenarios: the hooks a scenario script drives the app through, by Darwin notifications
//! named the scenario's notification prefix and a verb (`tools/ios-scenarios/`), the recording of how the scroll view
//! moves and of the fingers on the screen, the timing of when the app is told of them, draws, opens a menu and iOS
//! shows it, what the app reads of iOS's switch for capitals, the platform's own `UITextView` shown in place of the
//! app, for the scenario to compare with, a platform sheet over the app, and the alert that is open, which it reads and
//! whose field it gives another text as dictation does.
//!
//! It is a test-only crate: the iPhone program that ships never depends on it, so none of this is in it (ADR 0016).
//! `notebook-ios-scenarios` hands [`scene_watcher`] to the host. Every part is built for iOS alone but the app
//! with the sheet over it, [`AppBehindSheet`], and the clock a scenario moves on, [`clock_moved_on`]; on every other
//! platform the watcher does nothing.

#[cfg(target_os = "ios")]
mod alert_reading;
mod app_behind_sheet;
#[cfg(target_os = "ios")]
mod bar_readings;
#[cfg(target_os = "ios")]
mod capitals_switch;
#[cfg(target_os = "ios")]
mod caret_views;
#[cfg(target_os = "ios")]
mod child_readings;
mod clock_moved_on;
#[cfg(target_os = "ios")]
mod finger_recording;
#[cfg(target_os = "ios")]
mod hooks;
#[cfg(target_os = "ios")]
mod input_state;
#[cfg(target_os = "ios")]
mod json_text;
#[cfg(target_os = "ios")]
mod recording;
#[cfg(target_os = "ios")]
mod text_view_reference;
#[cfg(target_os = "ios")]
mod touch_timing;

pub use app_behind_sheet::AppBehindSheet;
pub use clock_moved_on::clock_moved_on;
use host_ios::SceneWatcher;

/// How the program runs a text input scenario.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scenario {
    /// What the name of each of the scenario's Darwin notifications starts with, before its verb.
    pub notification_prefix: String,
    /// When given, the program shows this text in the platform's own `UITextView` in place of the app, for the
    /// scenario to compare the app with.
    pub text_view_reference: Option<String>,
    /// Whether that `UITextView` ends at the top of the keyboard, as an app's does that keeps its text clear of it,
    /// rather than filling the scene.
    pub text_view_reference_above_keyboard: bool,
}

/// The scene watcher that runs `scenario`: it listens for the scenario's notifications and acts on the app, or on
/// the `UITextView` it shows in the app's place.
#[must_use]
pub fn scene_watcher(scenario: Scenario) -> Box<dyn SceneWatcher> {
    #[cfg(target_os = "ios")]
    {
        Box::new(ScenarioWatcher { scenario })
    }
    #[cfg(not(target_os = "ios"))]
    {
        drop(scenario);
        Box::new(NoScene)
    }
}

#[cfg(target_os = "ios")]
struct ScenarioWatcher {
    scenario: Scenario,
}

#[cfg(target_os = "ios")]
impl SceneWatcher for ScenarioWatcher {
    fn root_in_place_of_app(
        &mut self,
        mtm: objc2::MainThreadMarker,
        frame: objc2_core_foundation::CGRect,
    ) -> Option<objc2::rc::Retained<objc2_ui_kit::UIView>> {
        let text = self.scenario.text_view_reference.as_deref()?;
        let (root, text_view) = text_view_reference::reference_root(
            mtm,
            frame,
            text,
            self.scenario.text_view_reference_above_keyboard,
        );
        hooks::listen(
            self.scenario.clone(),
            hooks::HookTarget::Reference(objc2::rc::Weak::from(&*text_view)),
        );
        Some(root)
    }

    fn app_shown(&mut self, scene: host_ios::AppScene) {
        let read = capitals_switch::capitals_switch_as_read();
        let _ = std::fs::write(hooks::documents().join("capitals-switch.txt"), read);
        hooks::listen(self.scenario.clone(), hooks::HookTarget::App(scene));
    }
}

#[cfg(not(target_os = "ios"))]
struct NoScene;

#[cfg(not(target_os = "ios"))]
impl SceneWatcher for NoScene {}
