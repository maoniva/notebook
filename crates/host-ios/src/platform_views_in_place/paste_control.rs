use drawing::Colour;
use host_contract::PasteControlColours;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::CGFloat;
use objc2_ui_kit::{
    UIButtonConfigurationCornerStyle, UIColor, UIPasteControl, UIPasteControlConfiguration,
    UIPasteControlDisplayMode,
};

use crate::text_input_view::TextInputView;

/// The platform's paste control in these colours, which pastes into `target`.
///
/// UIKit draws it in a process of its own from colours fixed when it is made, and does not follow a dynamic colour into
/// another appearance, so new colours take a new control.
pub fn paste_control(
    PasteControlColours { ink, fill }: PasteControlColours,
    target: &TextInputView,
    mtm: MainThreadMarker,
) -> Retained<UIPasteControl> {
    let configuration = UIPasteControlConfiguration::new(mtm);
    configuration.setDisplayMode(UIPasteControlDisplayMode::LabelOnly);
    configuration.setCornerStyle(UIButtonConfigurationCornerStyle::Capsule);
    configuration.setBaseForegroundColor(Some(&ui_colour(ink)));
    configuration.setBaseBackgroundColor(Some(&ui_colour(fill)));
    let control = UIPasteControl::initWithConfiguration(UIPasteControl::alloc(mtm), &configuration);
    control.setTarget(Some(ProtocolObject::from_ref(target)));
    control
}

fn ui_colour(colour: Colour) -> Retained<UIColor> {
    let channel = |value: u8| CGFloat::from(value) / 255.0;
    UIColor::colorWithRed_green_blue_alpha(
        channel(colour.red),
        channel(colour.green),
        channel(colour.blue),
        channel(colour.alpha),
    )
}
