use objc2::rc::Retained;
use objc2_app_kit::{NSEventType, NSScrollView, NSWindow, NSWindowDelegate as _};
use objc2_core_graphics::CGScrollEventUnit;
use objc2_foundation::NSPoint;

use super::scroll_playing::{
    give_pressed_view, jump, knob_middle, mouse_event, note_list_scroll_view, post_mouse,
    press_and_release_key, press_escape, press_shift_and_right_arrow, selection_drag_point,
    selection_press_point, send_scroll_event, track_point,
};
use super::scroll_tracing::{Played, TRACING, Tracing, with_tracing};
use crate::scroll_trace::{ScrollInputStep, ScrollTraceEntry};
use host_macos::ScrollEventPhase;

pub(super) fn play(played: &Played) {
    let Some((window, scroll_view, pressed_pointer)) = what_input_goes_to() else {
        return;
    };
    let step = match *played {
        Played::Close => {
            close_though_its_buttons_are_faded(&window);
            return;
        }
        Played::Step(step) => step,
    };
    match step {
        ScrollInputStep::Gesture { gesture, delta_y } => {
            send_scroll_event(
                &scroll_view,
                CGScrollEventUnit::Pixel,
                (0.0, delta_y),
                gesture,
            );
        }
        ScrollInputStep::WheelClick { lines } => {
            send_scroll_event(
                &scroll_view,
                CGScrollEventUnit::Line,
                (0.0, f64::from(lines)),
                ScrollEventPhase::Absent,
            );
        }
        ScrollInputStep::NoteListWheelClick { lines } => {
            turn_note_list_wheel(&window, &scroll_view, lines);
        }
        ScrollInputStep::Key { text, command } => type_key(&window, text, command),
        ScrollInputStep::Click => {
            click(&window, selection_press_point(&scroll_view), || {});
        }
        ScrollInputStep::MenuButtonClick => click_menu_button(&window),
        ScrollInputStep::MenuDismissal => dismiss_menu(&window),
        ScrollInputStep::SelectionExtendedByAKey => press_shift_and_right_arrow(&window),
        ScrollInputStep::ScenarioStarted | ScrollInputStep::ScenarioStopped => {
            write_scenario_moment(step);
        }
        ScrollInputStep::Rest => {}
        ScrollInputStep::JumpToStart => jump(&scroll_view, false),
        ScrollInputStep::JumpToEnd => jump(&scroll_view, true),
        ScrollInputStep::KnobPress => press_knob(&window, &scroll_view),
        ScrollInputStep::KnobDrag { track_fraction } => {
            drag_knob(&window, &scroll_view, track_fraction);
        }
        ScrollInputStep::KnobRelease => release_knob(&window, pressed_pointer),
        ScrollInputStep::SelectionRelease => release_selection(&window, pressed_pointer),
        ScrollInputStep::SelectionPress => press_selection(&window, &scroll_view),
        ScrollInputStep::SelectionDrag { past_the_end } => {
            drag_selection(&window, &scroll_view, past_the_end);
        }
    }
}

fn what_input_goes_to() -> Option<(Retained<NSWindow>, Retained<NSScrollView>, Option<NSPoint>)> {
    TRACING.with_borrow(|slot| {
        slot.as_ref().map(|tracing| {
            (
                tracing.window.clone(),
                tracing.scroll_view.clone(),
                tracing.pressed_pointer,
            )
        })
    })
}

fn close_though_its_buttons_are_faded(window: &NSWindow) {
    if window
        .delegate()
        .is_none_or(|delegate| delegate.windowShouldClose(window))
    {
        window.close();
    }
}

fn turn_note_list_wheel(window: &NSWindow, scroll_view: &NSScrollView, lines: i32) {
    let Some(note_list) = note_list_scroll_view(window, scroll_view) else {
        eprintln!("input not given: the note list does not show");
        return;
    };
    let phase = ScrollEventPhase::Absent;
    let delta_y = f64::from(lines);
    with_tracing(|tracing| {
        let at_ms = tracing.ms_now();
        tracing.trace.entries.push(ScrollTraceEntry::ScrollEvent {
            at_ms,
            gesture: phase,
            momentum: phase,
            delta_y,
        });
    });
    send_scroll_event(&note_list, CGScrollEventUnit::Line, (0.0, delta_y), phase);
}

fn type_key(window: &NSWindow, text: &str, command: bool) {
    if !command {
        with_tracing(|tracing| {
            let at_ms = tracing.ms_now();
            tracing
                .trace
                .entries
                .push(ScrollTraceEntry::KeyTyped { at_ms });
        });
    }
    press_and_release_key(window, text, command);
}

fn write_scenario_moment(step: ScrollInputStep) {
    let moment = if step == ScrollInputStep::ScenarioStarted {
        "scenario started"
    } else {
        "scenario stopped"
    };
    with_tracing(|tracing| {
        if let Some(frame_log) = &tracing.frame_log {
            frame_log.happening(moment, "");
        }
    });
}

fn click_menu_button(window: &NSWindow) {
    let button_middle =
        TRACING.with_borrow(|slot| slot.as_ref().and_then(|tracing| tracing.menu.button_middle));
    let (Some(middle), Some(content_view)) = (button_middle, window.contentView()) else {
        eprintln!("input not given: the menu's button does not show");
        return;
    };
    let pointer = NSPoint::new(
        f64::from(middle.x),
        content_view.frame().size.height - f64::from(middle.y),
    );
    click(window, pointer, || {
        with_tracing(Tracing::note_menu_asked);
    });
}

fn dismiss_menu(window: &NSWindow) {
    let mut shown_by = None;
    with_tracing(|tracing| {
        shown_by = tracing
            .note_menu_dismissed()
            .then_some(tracing.menu.shown_by);
    });
    match shown_by {
        Some(menus) => press_escape(window, menus),
        None => eprintln!("input not given: no menu was asked for"),
    }
}

fn click(window: &NSWindow, pointer: NSPoint, before_the_release: impl FnOnce()) {
    let Some(view) = window
        .contentView()
        .and_then(|content_view| content_view.hitTest(pointer))
    else {
        eprintln!("input not given: no view is where the click goes");
        return;
    };
    let (Some(press), Some(release)) = (
        mouse_event(window, NSEventType::LeftMouseDown, pointer),
        mouse_event(window, NSEventType::LeftMouseUp, pointer),
    ) else {
        eprintln!("input not given: no mouse event was made");
        return;
    };
    view.mouseDown(&press);
    before_the_release();
    view.mouseUp(&release);
}

fn press_knob(window: &NSWindow, scroll_view: &NSScrollView) {
    let Some(scroller) = scroll_view.verticalScroller() else {
        return;
    };
    scroll_view.flashScrollers();
    let fraction = knob_middle(&scroller);
    let pointer = track_point(&scroller, fraction);
    note_knob_dragged(pointer, fraction);
    if let Some(press) = mouse_event(window, NSEventType::LeftMouseDown, pointer) {
        scroller.mouseDown(&press);
    }
}

fn release_knob(window: &NSWindow, pointer: Option<NSPoint>) {
    if let Some(pointer) = pointer {
        post_mouse(window, NSEventType::LeftMouseUp, pointer);
    }
}

fn drag_knob(window: &NSWindow, scroll_view: &NSScrollView, track_fraction: f64) {
    let Some(scroller) = scroll_view.verticalScroller() else {
        return;
    };
    let pointer = track_point(&scroller, track_fraction);
    post_mouse(window, NSEventType::LeftMouseDragged, pointer);
    note_knob_dragged(pointer, track_fraction);
}

fn note_knob_dragged(pointer: NSPoint, track_fraction: f64) {
    with_tracing(|tracing| {
        let at_ms = tracing.ms_now();
        tracing.pressed_pointer = Some(pointer);
        tracing.trace.entries.push(ScrollTraceEntry::KnobDragged {
            at_ms,
            track_fraction,
        });
    });
}

fn press_selection(window: &NSWindow, scroll_view: &NSScrollView) {
    let pointer = selection_press_point(scroll_view);
    let pressed_view = window
        .contentView()
        .and_then(|content_view| content_view.hitTest(pointer));
    with_tracing(|tracing| {
        tracing.pressed_pointer = Some(pointer);
        tracing.pressed_view.clone_from(&pressed_view);
    });
    if let (Some(view), Some(press)) = (
        pressed_view,
        mouse_event(window, NSEventType::LeftMouseDown, pointer),
    ) {
        view.mouseDown(&press);
    }
}

fn drag_selection(window: &NSWindow, scroll_view: &NSScrollView, past_the_end: f64) {
    let pointer = selection_drag_point(scroll_view, past_the_end);
    let pressed_view = TRACING.with_borrow(|slot| {
        slot.as_ref()
            .and_then(|tracing| tracing.pressed_view.clone())
    });
    give_pressed_view(
        window,
        pressed_view.as_deref(),
        NSEventType::LeftMouseDragged,
        pointer,
    );
    with_tracing(|tracing| {
        let at_ms = tracing.ms_now();
        tracing.pressed_pointer = Some(pointer);
        tracing
            .trace
            .entries
            .push(ScrollTraceEntry::SelectionDragged {
                at_ms,
                past_the_end,
            });
    });
}

fn release_selection(window: &NSWindow, pointer: Option<NSPoint>) {
    let Some(pointer) = pointer else {
        return;
    };
    let pressed_view = TRACING.with_borrow_mut(|slot| {
        slot.as_mut()
            .and_then(|tracing| tracing.pressed_view.take())
    });
    give_pressed_view(
        window,
        pressed_view.as_deref(),
        NSEventType::LeftMouseUp,
        pointer,
    );
}
