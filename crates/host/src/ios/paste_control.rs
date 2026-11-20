use geometry::Rect;
use objc2::MainThreadMarker;
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_ui_kit::{
    UIButtonConfigurationCornerStyle, UIColor, UIPasteControl, UIPasteControlConfiguration,
    UIPasteControlDisplayMode, UIView,
};

use super::text_input_view::TextInputView;

/// UIKit's own paste control, laid over the toolbar's Paste control where the app's frame names it, so that a paste
/// from the toolbar is the platform's own and iOS does not ask the person to allow it.
pub struct PlatformPasteControl {
    control: Retained<UIPasteControl>,
}

impl PlatformPasteControl {
    /// A paste control on `root`, over everything on it, hidden until a frame names its place, that pastes into
    /// `target`. It shows the word Paste in the label colour on the system background, in a capsule, as the toolbar's words
    /// are drawn.
    pub fn on(root: &UIView, target: &TextInputView, mtm: MainThreadMarker) -> Self {
        let configuration = UIPasteControlConfiguration::new(mtm);
        configuration.setDisplayMode(UIPasteControlDisplayMode::LabelOnly);
        configuration.setCornerStyle(UIButtonConfigurationCornerStyle::Capsule);
        configuration.setBaseForegroundColor(Some(&UIColor::labelColor()));
        configuration.setBaseBackgroundColor(Some(&UIColor::systemBackgroundColor()));
        let control =
            UIPasteControl::initWithConfiguration(UIPasteControl::alloc(mtm), &configuration);
        control.setTarget(Some(ProtocolObject::from_ref(target)));
        control.setHidden(true);
        root.addSubview(&control);
        Self { control }
    }

    /// Lays the control over `place`, in the app area, which is the root view's coordinates, or hides it.
    pub fn place(&self, place: Option<Rect>) {
        let Some(rect) = place else {
            self.control.setHidden(true);
            return;
        };
        let frame = CGRect::new(
            CGPoint::new(f64::from(rect.origin.x), f64::from(rect.origin.y)),
            CGSize::new(f64::from(rect.size.width), f64::from(rect.size.height)),
        );
        if self.control.frame() != frame {
            self.control.setFrame(frame);
        }
        self.control.setHidden(false);
    }
}
