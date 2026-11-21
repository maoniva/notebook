use geometry::whole_pixels_nearest;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSScrollView, NSScroller,
    NSScrollerPart, NSWindow,
};
use objc2_core_graphics::{CGEvent, CGEventField, CGScrollEventUnit};
use objc2_foundation::NSPoint;
use objc2_quartz_core::CACurrentMediaTime;

use super::ScrollEventPhase;

pub fn knob_middle(scroller: &NSScroller) -> f64 {
    let proportion = scroller.knobProportion();
    scroller
        .doubleValue()
        .mul_add(1.0 - proportion, proportion / 2.0)
}

const fn scroll_phase_code(phase: ScrollEventPhase) -> i64 {
    match phase {
        ScrollEventPhase::Absent => 0,
        ScrollEventPhase::Began => 1,
        ScrollEventPhase::Changed => 2,
        ScrollEventPhase::Ended => 4,
        ScrollEventPhase::Cancelled => 8,
        ScrollEventPhase::MayBegin => 128,
        ScrollEventPhase::Stationary => 0x10,
    }
}

/// Sends the scroll view a scroll event made as the system makes one, in process, moving `(delta_x, delta_y)`.
pub fn send_scroll_event(
    scroll_view: &NSScrollView,
    unit: CGScrollEventUnit,
    (delta_x, delta_y): (f64, f64),
    gesture: ScrollEventPhase,
) {
    let whole_y = whole_pixels_nearest(delta_y);
    let whole_x = whole_pixels_nearest(delta_x);
    let Some(event) = CGEvent::new_scroll_wheel_event2(None, unit, 2, whole_y, whole_x, 0) else {
        return;
    };
    let continuous = unit == CGScrollEventUnit::Pixel;
    CGEvent::set_integer_value_field(
        Some(&event),
        CGEventField::ScrollWheelEventIsContinuous,
        i64::from(continuous),
    );
    if continuous {
        for (field, delta) in [
            (CGEventField::ScrollWheelEventPointDeltaAxis1, delta_y),
            (CGEventField::ScrollWheelEventFixedPtDeltaAxis1, delta_y),
            (CGEventField::ScrollWheelEventPointDeltaAxis2, delta_x),
            (CGEventField::ScrollWheelEventFixedPtDeltaAxis2, delta_x),
        ] {
            CGEvent::set_double_value_field(Some(&event), field, delta);
        }
        CGEvent::set_integer_value_field(
            Some(&event),
            CGEventField::ScrollWheelEventScrollPhase,
            scroll_phase_code(gesture),
        );
    }
    if let Some(event) = NSEvent::eventWithCGEvent(&event) {
        scroll_view.scrollWheel(&event);
    }
}

pub fn jump(scroll_view: &NSScrollView, to_the_end: bool) {
    let clip_view = scroll_view.contentView();
    let y = if to_the_end {
        let extent = scroll_view
            .documentView()
            .map_or(0.0, |document_view| document_view.frame().size.height);
        (extent - clip_view.bounds().size.height).max(0.0)
    } else {
        0.0
    };
    clip_view.scrollToPoint(NSPoint::new(0.0, y));
    scroll_view.reflectScrolledClipView(&clip_view);
}

pub fn track_point(scroller: &NSScroller, track_fraction: f64) -> NSPoint {
    let track = scroller.rectForPart(NSScrollerPart::KnobSlot);
    let x = track.origin.x + track.size.width / 2.0;
    let along = track.size.height * track_fraction;
    let y = if scroller.isFlipped() {
        track.origin.y + along
    } else {
        track.origin.y + track.size.height - along
    };
    scroller.convertPoint_toView(NSPoint::new(x, y), None)
}

pub fn post_mouse(window: &NSWindow, kind: NSEventType, location: NSPoint) {
    if let Some(event) = mouse_event(window, kind, location) {
        NSApplication::sharedApplication(MainThreadMarker::from(window))
            .postEvent_atStart(&event, false);
    }
}

pub fn mouse_event(
    window: &NSWindow,
    kind: NSEventType,
    location: NSPoint,
) -> Option<Retained<NSEvent>> {
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        kind,
        location,
        NSEventModifierFlags::empty(),
        CACurrentMediaTime(),
        window.windowNumber(),
        None,
        0,
        1,
        1.0,
    )
}
