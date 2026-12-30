use geometry::{Size, pixels_from_f64};
use host_contract::{ScrollAxis, SegmentedControlContent, SlotKey};
use host_shared::PlatformSegmentedControls;
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_core_foundation::CGSize;
use objc2_foundation::{NSArray, NSInteger, NSObject, NSString};
use objc2_ui_kit::{
    NSObjectUIAccessibility, UIControl, UIControlEvents, UIGestureRecognizer, UIResponder,
    UISegmentedControl, UISegmentedControlNoSegment, UIView,
};

use crate::scroll_view::{is_pan_of_a_scroll_view, pan_is_across};
use crate::text_input_view::TextInputView;

const NO_SEGMENT: NSInteger = UISegmentedControlNoSegment as NSInteger;

pub struct SegmentedControlIvars {
    slot: SlotKey,
    target: Weak<TextInputView>,
    label: &'static str,
    segments: Vec<&'static str>,
}

define_class!(
    #[unsafe(super(UISegmentedControl, UIControl, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HostSegmentedControl"]
    #[ivars = SegmentedControlIvars]
    pub struct HostSegmentedControl;

    impl HostSegmentedControl {
        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn gesture_recognizer_should_begin(&self, recognizer: &UIGestureRecognizer) -> bool {
            // SAFETY: `gestureRecognizerShouldBegin:` takes a gesture recognizer and returns a `BOOL`, on UIView as
            // here, and is called with the argument UIKit passed.
            (is_pan_of_a_scroll_view(recognizer)
                && !pan_is_across(recognizer, self, ScrollAxis::Vertical))
                || unsafe { msg_send![super(self), gestureRecognizerShouldBegin: recognizer] }
        }

        #[unsafe(method(segmentChosen:))]
        fn segment_chosen(&self, _control: &AnyObject) {
            if let Ok(segment) = usize::try_from(self.selectedSegmentIndex())
                && let Some(target) = self.ivars().target.load()
            {
                target.choose_platform_segment(self.ivars().slot, segment);
            }
        }

        #[unsafe(method(fingerLifted:))]
        fn finger_lifted(&self, _control: &AnyObject) {
            if let Some(target) = self.ivars().target.load() {
                target.need_layout_of_host();
            }
        }
    }
);

impl HostSegmentedControl {
    /// The control for `slot`, with the segments and the label of `content`.
    ///
    /// It tells `target`'s app of each segment the person chooses. `UIKit`'s own keeps every pan that begins on it. This
    /// one lets the pan of a scroll view that goes up or down take the finger from it, which leaves the choice as it was,
    /// and no other pan: a drag across that slants would otherwise lose the finger to the sheet's own.
    pub fn new(
        mtm: MainThreadMarker,
        slot: SlotKey,
        content: &SegmentedControlContent,
        target: &TextInputView,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(SegmentedControlIvars {
            slot,
            target: Weak::from(target),
            label: content.label,
            segments: content.segments.clone(),
        });
        let items = titles(&content.segments);
        // SAFETY: `initWithItems:` is an initialiser of UISegmentedControl's, and takes an array of the strings its
        // segments show.
        let control: Retained<Self> = unsafe { msg_send![super(this), initWithItems: &*items] };
        control.setAccessibilityLabel(Some(&NSString::from_str(content.label)), mtm);
        let own: &AnyObject = control.as_ref();
        // SAFETY: the control holds its targets weakly and is this one itself, which defines the method, which takes the
        // control as its one argument.
        unsafe {
            control.addTarget_action_forControlEvents(
                Some(own),
                sel!(segmentChosen:),
                UIControlEvents::ValueChanged,
            );
        };
        let lifted = UIControlEvents::TouchUpInside
            | UIControlEvents::TouchUpOutside
            | UIControlEvents::TouchCancel;
        // SAFETY: the control is its own target here too, and defines the method, which takes it as its one argument.
        unsafe {
            control.addTarget_action_forControlEvents(Some(own), sel!(fingerLifted:), lifted);
        };
        control
    }

    /// Whether it has the segments and the label of `content`.
    pub fn is_for(&self, content: &SegmentedControlContent) -> bool {
        self.ivars().label == content.label && self.ivars().segments == content.segments
    }

    /// Shows the segment at `chosen` as the chosen one, or none. While a finger is on the control it is left alone, and
    /// the layout pass asked for as the finger lifts shows it.
    pub fn show_chosen(&self, chosen: Option<usize>) {
        let chosen = chosen
            .and_then(|segment| NSInteger::try_from(segment).ok())
            .unwrap_or(NO_SEGMENT);
        if !self.isTracking() && self.selectedSegmentIndex() != chosen {
            self.setSelectedSegmentIndex(chosen);
        }
    }
}

/// How large `UIKit` makes its segmented controls, for the host to tell the app.
#[derive(Debug)]
pub struct SegmentedControlSizes {
    mtm: MainThreadMarker,
}

impl SegmentedControlSizes {
    /// The sizes, measured on the main thread.
    pub const fn new(mtm: MainThreadMarker) -> Self {
        Self { mtm }
    }
}

impl PlatformSegmentedControls for SegmentedControlSizes {
    fn natural_size(&mut self, segments: &[&'static str]) -> Size {
        let items = titles(segments);
        // SAFETY: `initWithItems:` takes an array of the strings its segments show.
        let control = unsafe {
            UISegmentedControl::initWithItems(UISegmentedControl::alloc(self.mtm), Some(&items))
        };
        let CGSize { width, height } = control.sizeThatFits(CGSize::ZERO);
        Size::new(
            pixels_from_f64(width.ceil()),
            pixels_from_f64(height.ceil()),
        )
    }
}

fn titles(segments: &[&'static str]) -> Retained<NSArray> {
    let titles: Vec<Retained<AnyObject>> = (segments.iter())
        .map(|words| Retained::into_super(Retained::into_super(NSString::from_str(words))))
        .collect();
    NSArray::from_retained_slice(&titles)
}
