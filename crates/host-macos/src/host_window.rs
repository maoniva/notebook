use std::cell::Cell;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, NSObjectProtocol};
use objc2::{
    ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSBackingStoreType, NSResponder, NSView, NSWindow, NSWindowButton, NSWindowStyleMask,
    NSWorkspace,
};
use objc2_foundation::{NSDictionary, NSMutableDictionary, NSNumber, NSObject, NSRect, NSString};

use crate::window_chrome::{WindowChrome, WindowChromeChange, WindowEdgeParts, rim_density_scaled};

type ShadowParameters = NSDictionary<NSString, NSObject>;

#[derive(Debug, Default)]
pub struct HostWindowIvars {
    chrome: Cell<WindowChrome>,
}

define_class!(
    #[unsafe(super(NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostWindow"]
    #[ivars = HostWindowIvars]
    #[derive(Debug)]
    pub struct HostWindow;

    unsafe impl NSObjectProtocol for HostWindow {}

    impl HostWindow {
        #[unsafe(method_id(shadowParameters))]
        fn shadow_parameters(&self) -> Option<Retained<ShadowParameters>> {
            self.shadow_parameters_with_rim()
        }
    }
);

impl HostWindow {
    /// The host's window, whose inside lies at `frame`, not shown yet, with its own buttons and its edge at full
    /// strength.
    ///
    /// The edge rests on two private parts of `AppKit`: the method `shadowParameters` of a window, for its four sides,
    /// and the view that draws the line along the top. Where either is missing, that part stays as the system draws it.
    pub fn new(mtm: MainThreadMarker, frame: NSRect, style: NSWindowStyleMask) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(HostWindowIvars::default());
        // SAFETY: this is NSWindow's designated initialiser, which takes a rectangle, a style made of AppKit's own
        // flags, a backing store and whether to put off making the window's device, on the main thread.
        unsafe {
            msg_send![
                super(this),
                initWithContentRect: frame,
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        }
    }

    /// Draws the window's own buttons this opaque from now on, from 0 to 1, or once `VoiceOver` no longer runs.
    pub fn ask_buttons_opacity(&self, opacity: f32) {
        self.change_chrome(|chrome| chrome.ask_buttons(opacity));
    }

    /// Draws the window's edge this opaque from now on, from 0 to 1, or once `VoiceOver` no longer runs.
    pub fn ask_edge_opacity(&self, opacity: f32) {
        self.change_chrome(|chrome| chrome.ask_edge(opacity));
    }

    /// Takes up whether `VoiceOver` runs now.
    pub fn follow_voiceover(&self) {
        let runs = NSWorkspace::sharedWorkspace().isVoiceOverEnabled();
        self.change_chrome(|chrome| chrome.follow_voiceover(runs));
    }

    /// Gives the window's own buttons and its edge their opacity again, after a change to the title bar that may have
    /// made their views anew.
    pub fn apply_chrome_opacity_again(&self) {
        self.change_chrome(|_| {});
    }

    fn shadow_parameters_with_rim(&self) -> Option<Retained<ShadowParameters>> {
        if !has_shadow_parameters() {
            return None;
        }
        // SAFETY: NSWindow answers `shadowParameters`, as was just looked up, with no arguments and a dictionary of
        // names to numbers, or nil.
        let parameters: Option<Retained<ShadowParameters>> =
            unsafe { msg_send![super(self), shadowParameters] };
        parameters
            .map(|parameters| with_rim_at(&parameters, self.ivars().chrome.get().edge_opacity()))
    }

    fn change_chrome(&self, change: impl FnOnce(&mut WindowChrome)) {
        let mut chrome = self.ivars().chrome.get();
        change(&mut chrome);
        let top_line = self.top_line_view();
        let changes = chrome.changes(WindowEdgeParts {
            rim: has_shadow_parameters(),
            top_line: top_line.is_some(),
        });
        self.ivars().chrome.set(chrome);
        for change in changes {
            match change {
                WindowChromeChange::ButtonsOpacity(opacity) => self.set_buttons_opacity(opacity),
                WindowChromeChange::TopLineOpacity(opacity) => {
                    if let Some(top_line) = &top_line {
                        top_line.setAlphaValue(opacity);
                    }
                }
                WindowChromeChange::RimReadAgain => {
                    if self.hasShadow() {
                        self.setHasShadow(false);
                        self.setHasShadow(true);
                    }
                }
            }
        }
    }

    fn set_buttons_opacity(&self, opacity: f64) {
        for kind in [
            NSWindowButton::CloseButton,
            NSWindowButton::MiniaturizeButton,
            NSWindowButton::ZoomButton,
        ] {
            if let Some(button) = self.standardWindowButton(kind) {
                button.setAlphaValue(opacity);
            }
        }
    }

    fn top_line_view(&self) -> Option<Retained<NSView>> {
        let class = AnyClass::get(c"_NSTitlebarDecorationView")?;
        let close = self.standardWindowButton(NSWindowButton::CloseButton)?;
        let mut above = Some(close.into_super().into_super());
        while let Some(view) = above {
            // SAFETY: a view's superview is a view the window keeps, read on the main thread and retained at once.
            above = unsafe { view.superview() };
            let found = view
                .subviews()
                .iter()
                .find(|subview| subview.isKindOfClass(class));
            if found.is_some() {
                return found;
            }
        }
        None
    }
}

/// Draws the own buttons of `window`, which [`make_window`](crate::parts::make_window) made, this opaque, from 0 to 1.
pub fn set_window_buttons_opacity(window: &NSWindow, opacity: f32) {
    if let Some(window) = window.downcast_ref::<HostWindow>() {
        window.ask_buttons_opacity(opacity);
    }
}

/// Draws the edge of `window`, which [`make_window`](crate::parts::make_window) made, this opaque, from 0 to 1.
pub fn set_window_edge_opacity(window: &NSWindow, opacity: f32) {
    if let Some(window) = window.downcast_ref::<HostWindow>() {
        window.ask_edge_opacity(opacity);
    }
}

fn has_shadow_parameters() -> bool {
    NSWindow::class()
        .instance_method(sel!(shadowParameters))
        .is_some()
}

fn with_rim_at(parameters: &ShadowParameters, opacity: f64) -> Retained<ShadowParameters> {
    let changed = NSMutableDictionary::dictionaryWithDictionary(parameters);
    let (names, values) = parameters.to_vecs();
    for (name, value) in names.iter().zip(values) {
        let Ok(density) = value.downcast::<NSNumber>() else {
            continue;
        };
        if let Some(density) = rim_density_scaled(&name.to_string(), density.doubleValue(), opacity)
        {
            changed.insert(&**name, &*NSNumber::new_f64(density));
        }
    }
    changed.into_super()
}
