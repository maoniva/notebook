use geometry::{Point, Rect, Size};
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use interface_kit::Theme;
use notebook_editor::{Action, action_named};
use notebook_model::Formats;
use notebook_toolbar::{TOOLBAR_CONTROLS, Toolbar};
use text_layout::Fonts;

fn toolbar_in(width: f32, height: f32) -> Toolbar {
    let mut toolbar = Toolbar::new(&mut Fonts::bundled(), Theme::LIGHT);
    toolbar.place_in(Size::new(width, height));
    toolbar
}

const fn mouse(phase: PointerPhase, x: f32, y: f32) -> PointerEvent {
    PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase,
        position: Point::new(x, y),
        button: Some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn every_toolbar_control_names_an_action_from_the_table() {
    for control in TOOLBAR_CONTROLS {
        assert!(
            action_named(control.action_name).is_some(),
            "the toolbar control {:?} names no action from the table",
            control.label
        );
    }
}

#[test]
fn the_toolbar_holds_the_five_formats_in_order() {
    let names: Vec<&str> = TOOLBAR_CONTROLS
        .iter()
        .map(|control| control.action_name)
        .collect();
    assert_eq!(
        names,
        ["bold", "italic", "underline", "strikethrough", "highlight"]
    );
}

#[test]
fn the_toolbar_floats_in_the_middle_of_the_bottom_of_the_app_area() {
    assert_eq!(
        toolbar_in(800.0, 600.0).rect(),
        Rect::new(Point::new(326.0, 548.0), Size::new(148.0, 36.0))
    );
    assert_eq!(
        toolbar_in(375.0, 667.0).rect(),
        Rect::new(Point::new(113.0, 615.0), Size::new(148.0, 36.0))
    );
}

#[test]
fn pressing_a_control_names_its_action_on_the_release() {
    let mut toolbar = toolbar_in(800.0, 600.0);
    let italic = toolbar.control_rects()[1];
    assert_eq!(italic.0, "italic");
    let middle = Point::new(
        italic.1.origin.x + italic.1.size.width / 2.0,
        italic.1.origin.y + italic.1.size.height / 2.0,
    );
    let pressed = toolbar.handle_pointer(&mouse(PointerPhase::Down, middle.x, middle.y));
    assert!(pressed.taken);
    assert_eq!(pressed.action, None);
    let released = toolbar.handle_pointer(&mouse(PointerPhase::Up, middle.x, middle.y));
    assert_eq!(released.action, Some(Action::ToggleFormat(Formats::ITALIC)));
}

#[test]
fn each_format_control_is_shown_on_when_its_format_is() {
    let mut toolbar = toolbar_in(800.0, 600.0);
    assert!(toolbar.show_formats(Formats::BOLD.with(Formats::HIGHLIGHT)));
    let on: Vec<bool> = (0..5)
        .map(|index| toolbar.row().control_look(index).unwrap().on)
        .collect();
    assert_eq!(on, [true, false, false, false, true]);
    assert!(!toolbar.show_formats(Formats::BOLD.with(Formats::HIGHLIGHT)));
    toolbar.show_formats(Formats::NONE);
    assert!((0..5).all(|index| !toolbar.row().control_look(index).unwrap().on));
}
