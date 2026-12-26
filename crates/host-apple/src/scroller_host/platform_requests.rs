use host_contract::{
    App, AppearanceAsked, EventOutcome, HostEventKind, HostTime, MenuBar, PointerShape, RequestId,
    ScrollEvent, ServiceRequest, WindowGrowth, WindowPlace,
};

use geometry::Size;

use super::ScrollerHost;
use host_contract::ServiceResult;

use host_shared::{
    PlatformClipboard, PlatformHaptics, PlatformKeyStore, PlatformServices, service_result,
};

#[derive(Debug, Default)]
pub(super) struct PlatformRequests {
    pub(super) services_to_answer: Vec<(RequestId, ServiceRequest)>,
    clipboard: Option<Box<dyn PlatformClipboard>>,
    haptics: Option<Box<dyn PlatformHaptics>>,
    key_store: Option<Box<dyn PlatformKeyStore>>,
    pub(super) wake_at: Option<HostTime>,
    pub(super) pointer_shape: Option<PointerShape>,
    pub(super) edit_menu_wanted: bool,
    pub(super) paste_control: Option<host_contract::PlatformPasteControl>,
    pub(super) pasted_formats: Option<Vec<String>>,
    window_place: Option<WindowPlace>,
    window_changes: Vec<WindowChange>,
    appearance: Option<AppearanceAsked>,
    menu_bar: MenuBar,
    menu_bar_changed: bool,
}

impl PlatformRequests {
    pub(super) fn set_menu_bar(&mut self, menu_bar: MenuBar) {
        self.menu_bar = menu_bar;
        self.menu_bar_changed = true;
    }

    pub(super) const fn set_appearance(&mut self, appearance: AppearanceAsked) {
        self.appearance = Some(appearance);
    }

    pub(super) fn change_window(&mut self, change: WindowChange) {
        self.window_changes.push(change);
    }

    pub(super) fn fade_chrome(&mut self, opacity: f32) {
        self.change_window(WindowChange::ChromeOpacity(opacity));
    }
}

/// A change to the window that the app asked for, in points, which the caller makes to a window of its own and a host
/// with no window of its own leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowChange {
    /// The least size of the window's inside. A window under it is enlarged to it, keeping its top left corner.
    LeastSize(Size),
    /// Widen the window's inside by `left` on its left and `right` on its right, keeping the rest where it is on the
    /// screen.
    Grow {
        /// How far the left edge moves out.
        left: f32,
        /// How far the right edge moves out.
        right: f32,
        /// How the app would like it made: at once, or along a spring.
        motion: host_contract::WindowGrowthMotion,
    },
    /// Draw the window's own buttons and its edge this opaque, from 0 to 1.
    ChromeOpacity(f32),
}

impl<A: App> ScrollerHost<A> {
    /// Answers the app's clipboard requests from `clipboard` from now on, in place of answering them unavailable.
    /// Haptics are played only on the haptics given to [`Self::use_haptics`].
    pub fn use_clipboard(&mut self, clipboard: Box<dyn PlatformClipboard>) {
        self.platform.clipboard = Some(clipboard);
    }

    /// Plays the app's haptics on `haptics` from now on, and answers each `HapticPlayed`, in place of answering
    /// them unavailable.
    pub fn use_haptics(&mut self, haptics: Box<dyn PlatformHaptics>) {
        self.platform.haptics = Some(haptics);
    }

    /// Answers the app's key store requests from `key_store` from now on, in place of answering them unavailable.
    pub fn use_key_store(&mut self, key_store: Box<dyn PlatformKeyStore>) {
        self.platform.key_store = Some(key_store);
    }

    /// The time the app last asked to be woken at, if it is waiting for one.
    pub const fn wake_at(&self) -> Option<HostTime> {
        self.platform.wake_at
    }

    /// Wakes the app if the time it asked to be woken at has come by `now`.
    pub fn wake_if_due(&mut self, now: HostTime) {
        if self.platform.wake_at.is_some_and(|wake_at| wake_at <= now) {
            self.platform.wake_at = None;
            self.deliver(now, HostEventKind::Wake);
        }
    }

    /// The pointer shape the app asked for since the last call, the last of several, which the caller shows.
    pub const fn take_pointer_shape(&mut self) -> Option<PointerShape> {
        self.platform.pointer_shape.take()
    }

    /// The changes to the window the app asked for since the last call, in order, which the caller makes.
    pub fn take_window_changes(&mut self) -> Vec<WindowChange> {
        std::mem::take(&mut self.platform.window_changes)
    }

    /// Tells the app whether the window can grow, and on which side, if that changed: a window in full screen
    /// cannot.
    pub fn set_window_growth(&mut self, growth: WindowGrowth, now: HostTime) {
        if growth == self.state.abilities.window_growth {
            return;
        }
        self.state.abilities.window_growth = growth;
        self.deliver(now, HostEventKind::StateChanged(self.state.clone()));
    }

    /// Passes the app scrolling input that no scroll view of the platform's took, such as a sideways swipe over a
    /// scroll view that scrolls up and down.
    pub fn pass_on_scroll(&mut self, scroll: ScrollEvent, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::Scroll(scroll))
    }

    /// The appearance the app asked the platform to draw in since the last call, the last of several, which the caller
    /// gives the window.
    pub const fn take_appearance(&mut self) -> Option<AppearanceAsked> {
        self.platform.appearance.take()
    }

    /// What the app last put in the menu bar, if it changed it since the last call, which the caller shows beside the
    /// platform's own.
    pub fn take_menu_bar(&mut self) -> Option<MenuBar> {
        std::mem::take(&mut self.platform.menu_bar_changed).then(|| self.platform.menu_bar.clone())
    }

    /// Whether the item of the menu bar that names `action` can be chosen now, which the platform asks as a menu opens
    /// and as an item's key arrives. What the clipboard holds is looked up now, and an item that turns on it can be
    /// chosen when the clipboard cannot tell, so that no paste is refused on a guess.
    pub fn menu_bar_item_is_enabled(&mut self, action: &str) -> bool {
        let PlatformRequests {
            menu_bar,
            clipboard,
            ..
        } = &mut self.platform;
        let item = menu_bar.items().find(|item| item.action == action);
        item.is_some_and(|item| {
            item.enabled.is_enabled_now(|formats| {
                clipboard
                    .as_mut()
                    .is_none_or(|clipboard| clipboard.holds(formats).unwrap_or(true))
            })
        })
    }

    /// Tells the app the person chose the item of the menu bar that names `action`.
    pub fn choose_menu_bar_item(&mut self, action: String, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::MenuBarItemChosen { action })
    }

    /// Whether the app asked to show the platform's edit menu since the last call, which the caller shows.
    pub const fn take_edit_menu_wanted(&mut self) -> bool {
        std::mem::replace(&mut self.platform.edit_menu_wanted, false)
    }

    /// The formats the app last asked to read from or check the clipboard for, since the last call: those it pastes,
    /// which the platform's paste control accepts.
    pub const fn take_pasted_formats(&mut self) -> Option<Vec<String>> {
        self.platform.pasted_formats.take()
    }

    /// Where and how the last frame asked for the platform's paste control, or `None`.
    pub const fn paste_control(&self) -> Option<host_contract::PlatformPasteControl> {
        self.platform.paste_control
    }

    /// Tells the app the platform warned that memory is short. The caller lets go of its renderer's kept images itself.
    pub fn warn_of_low_memory(&mut self, now: HostTime) -> EventOutcome {
        self.deliver(now, HostEventKind::MemoryWarning)
    }

    /// Tells the app where the window is, unless that is where it was last reported.
    pub fn report_window_place(&mut self, place: WindowPlace, now: HostTime) -> EventOutcome {
        if self.platform.window_place == Some(place) {
            return EventOutcome::Ignored;
        }
        self.platform.window_place = Some(place);
        self.deliver(now, HostEventKind::WindowPlaced(place))
    }

    pub(super) fn answer_services(&mut self, now: HostTime) {
        for (id, service) in std::mem::take(&mut self.platform.services_to_answer) {
            let result = match (service, self.platform.haptics.as_deref_mut()) {
                (ServiceRequest::PlayHaptic(haptic), Some(haptics)) => {
                    haptics.play(haptic);
                    ServiceResult::HapticPlayed
                }
                (service, _) => service_result(
                    PlatformServices {
                        clipboard: self.platform.clipboard.as_deref_mut(),
                        key_store: self.platform.key_store.as_deref_mut(),
                    },
                    service,
                ),
            };
            self.deliver(now, HostEventKind::ServiceReply { id, result });
        }
    }
}
