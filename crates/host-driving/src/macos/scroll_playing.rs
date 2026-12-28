use geometry::whole_pixels_nearest;
use objc2::rc::Retained;
use objc2::{ClassType, MainThreadMarker};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSScrollView, NSScroller,
    NSScrollerPart, NSTextView, NSView, NSWindow,
};
use objc2_core_graphics::{CGEvent, CGEventField, CGScrollEventUnit};
use objc2_foundation::{NSObjectProtocol, NSPoint, NSString};
use objc2_quartz_core::CACurrentMediaTime;

use host_contract::{Menus, NamedKey};
use host_macos::{ScrollEventPhase, key_code_of};

const NOTE_LIST_MIDDLE_FROM_THE_LEFT: f64 = 120.0;
const ESCAPE_CHARACTER: &str = "\u{1B}";
const RIGHT_ARROW_CHARACTER: &str = "\u{F703}";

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
        eprintln!("input not given: no scroll event was made");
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
    } else {
        eprintln!("input not given: AppKit made no event of the scroll");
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

pub fn selection_press_point(scroll_view: &NSScrollView) -> NSPoint {
    let frame = scroll_view.convertRect_toView(scroll_view.bounds(), None);
    NSPoint::new(
        frame.origin.x + frame.size.width / 2.0,
        frame.origin.y + frame.size.height / 2.0,
    )
}

pub fn selection_drag_point(scroll_view: &NSScrollView, past_the_end: f64) -> NSPoint {
    let frame = scroll_view.convertRect_toView(scroll_view.bounds(), None);
    let y = if past_the_end < 0.0 {
        frame.origin.y + frame.size.height - past_the_end
    } else {
        frame.origin.y - past_the_end
    };
    NSPoint::new(frame.origin.x + frame.size.width / 2.0, y)
}

/// Gives a drag or a release at `pointer` to the view a selection drag pressed: posted to the program's queue for an
/// `NSTextView`, whose own tracking loop takes it, and straight to any other view.
pub fn give_pressed_view(
    window: &NSWindow,
    pressed_view: Option<&NSView>,
    kind: NSEventType,
    pointer: NSPoint,
) {
    match pressed_view {
        Some(view) if !view.isKindOfClass(NSTextView::class()) => {
            if let Some(event) = mouse_event(window, kind, pointer) {
                if kind == NSEventType::LeftMouseUp {
                    view.mouseUp(&event);
                } else {
                    view.mouseDragged(&event);
                }
            }
        }
        _ => post_mouse(window, kind, pointer),
    }
}

/// Gives the window's first responder a key pressed and let go: one that types `text`, or with ⌘ held, a shortcut.
pub fn press_and_release_key(window: &NSWindow, text: &str, command: bool) {
    let flags = if command {
        NSEventModifierFlags::Command
    } else {
        NSEventModifierFlags::empty()
    };
    give_key(window, 0, text, flags);
}

/// Gives the window's first responder the right arrow key pressed and let go with Shift held.
pub fn press_shift_and_right_arrow(window: &NSWindow) {
    if let Some(key_code) = key_code_of(NamedKey::ArrowRight) {
        give_key(
            window,
            key_code,
            RIGHT_ARROW_CHARACTER,
            NSEventModifierFlags::Shift
                | NSEventModifierFlags::Function
                | NSEventModifierFlags::NumericPad,
        );
    } else {
        eprintln!("input not given: the right arrow key has no key code");
    }
}

/// Gives Escape to an open menu: to the window's first responder for a menu the kit draws, and otherwise to the
/// program's queue, where the loop of an open `NSMenu` takes the press. The release would come after the menu closed, so
/// that menu gets none.
pub fn press_escape(window: &NSWindow, menus: Menus) {
    let Some(key_code) = key_code_of(NamedKey::Escape) else {
        eprintln!("input not given: Escape has no key code");
        return;
    };
    let flags = NSEventModifierFlags::empty();
    if menus == Menus::Drawn {
        give_key(window, key_code, ESCAPE_CHARACTER, flags);
        return;
    }
    let press = key_event(
        window,
        NSEventType::KeyDown,
        key_code,
        ESCAPE_CHARACTER,
        flags,
    );
    if let Some(press) = press {
        NSApplication::sharedApplication(MainThreadMarker::from(window))
            .postEvent_atStart(&press, false);
    }
}

fn give_key(window: &NSWindow, key_code: u16, text: &str, flags: NSEventModifierFlags) {
    let Some(responder) = window.firstResponder() else {
        eprintln!("input not given: nothing in the window takes keys");
        return;
    };
    for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
        let Some(event) = key_event(window, kind, key_code, text, flags) else {
            eprintln!("input not given: no key event was made");
            return;
        };
        if kind == NSEventType::KeyDown {
            responder.keyDown(&event);
        } else {
            responder.keyUp(&event);
        }
    }
}

fn key_event(
    window: &NSWindow,
    kind: NSEventType,
    key_code: u16,
    text: &str,
    flags: NSEventModifierFlags,
) -> Option<Retained<NSEvent>> {
    let characters = NSString::from_str(text);
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        kind,
        NSPoint::ZERO,
        flags,
        CACurrentMediaTime(),
        window.windowNumber(),
        None,
        &characters,
        &characters,
        false,
        key_code,
    )
}

/// The scroll view under the middle of the note list, where the notes sidebar shows it, other than `scroll_view`.
pub fn note_list_scroll_view(
    window: &NSWindow,
    scroll_view: &NSScrollView,
) -> Option<Retained<NSScrollView>> {
    let content_view = window.contentView()?;
    let frame = content_view.convertRect_toView(content_view.bounds(), None);
    let pointer = NSPoint::new(
        frame.origin.x + NOTE_LIST_MIDDLE_FROM_THE_LEFT,
        frame.origin.y + frame.size.height / 2.0,
    );
    let under = content_view.hitTest(pointer)?;
    let list = if under.isKindOfClass(NSScrollView::class()) {
        Retained::downcast::<NSScrollView>(under).ok()?
    } else {
        under.enclosingScrollView()?
    };
    (!std::ptr::eq(std::ptr::from_ref::<NSScrollView>(&list), scroll_view)).then_some(list)
}
