use geometry::{Point, Rect, Size};
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use interface_kit::Theme;
use notebook_editor::{Action, action_named};
use notebook_model::{Formats, Kind};
use notebook_toolbar::{TOOLBAR_CONTROLS, Toolbar, ToolbarState};
use text_layout::Fonts;

fn toolbar_for(pointer: PointerKind, width: f32) -> Toolbar {
    let mut toolbar = Toolbar::new(&mut Fonts::bundled(), Theme::LIGHT, pointer);
    toolbar.arrange_within(width);
    toolbar.place_at(Point::new(10.0, 20.0));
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

fn names(toolbar: &Toolbar) -> Vec<&'static str> {
    toolbar
        .control_rects()
        .iter()
        .map(|(name, _)| *name)
        .collect()
}

#[test]
fn every_toolbar_control_names_an_action_from_the_table() {
    let actions: Vec<(&str, Action)> = TOOLBAR_CONTROLS
        .iter()
        .map(|control| {
            let row = action_named(control.action_name).unwrap_or_else(|| {
                panic!("the toolbar control {:?} names no action", control.label)
            });
            (control.action_name, row.action)
        })
        .collect();
    assert_eq!(
        actions,
        [
            ("bold", Action::ToggleFormat(Formats::BOLD)),
            ("italic", Action::ToggleFormat(Formats::ITALIC)),
            ("underline", Action::ToggleFormat(Formats::UNDERLINE)),
            (
                "strikethrough",
                Action::ToggleFormat(Formats::STRIKETHROUGH)
            ),
            ("highlight", Action::ToggleFormat(Formats::HIGHLIGHT)),
            ("large heading", Action::SetKind(Kind::LargeHeading)),
            ("small heading", Action::SetKind(Kind::SmallHeading)),
            ("body", Action::SetKind(Kind::Body)),
            ("bullet", Action::ToggleListKind(Kind::Bullet)),
            ("numbered", Action::ToggleListKind(Kind::Numbered)),
            (
                "checkbox",
                Action::ToggleListKind(Kind::Checkbox { checked: false })
            ),
            ("outdent", Action::Outdent),
            ("indent", Action::Indent),
            ("undo", Action::Undo),
            ("redo", Action::Redo),
        ]
    );
}

#[test]
fn the_labels_are_letters_and_marks_the_bundled_fonts_hold() {
    let labels: Vec<&str> = TOOLBAR_CONTROLS
        .iter()
        .map(|control| control.label)
        .collect();
    assert_eq!(
        labels,
        [
            "B", "I", "U", "S", "A", "T1", "T2", "Aa", "•", "1.", "[ ]", "«", "»", "‹", "›"
        ]
    );
}

#[test]
fn a_mouse_has_every_control_but_undo_and_redo_in_one_row() {
    let toolbar = toolbar_for(PointerKind::Mouse, 800.0);
    assert_eq!(
        names(&toolbar),
        [
            "bold",
            "italic",
            "underline",
            "strikethrough",
            "highlight",
            "large heading",
            "small heading",
            "body",
            "bullet",
            "numbered",
            "checkbox",
            "outdent",
            "indent"
        ]
    );
    assert_eq!(
        toolbar.rect(),
        Rect::new(Point::new(10.0, 20.0), Size::new(372.0, 36.0))
    );
}

#[test]
fn a_finger_adds_undo_and_redo_and_a_narrow_app_area_takes_the_groups_onto_a_second_row() {
    let toolbar = toolbar_for(PointerKind::Finger, 366.0);
    assert_eq!(names(&toolbar)[13..], ["undo", "redo"]);
    assert_eq!(
        toolbar.rect(),
        Rect::new(Point::new(10.0, 20.0), Size::new(316.0, 76.0))
    );
    let rects = toolbar.control_rects();
    assert_eq!(
        [rects[0].1.origin, rects[10].1.origin, rects[11].1.origin],
        [
            Point::new(15.0, 25.0),
            Point::new(295.0, 25.0),
            Point::new(113.0, 65.0)
        ]
    );
}

#[test]
fn pressing_a_control_names_its_action_on_the_release() {
    let mut toolbar = toolbar_for(PointerKind::Mouse, 800.0);
    let (name, rect) = toolbar.control_rects()[6];
    assert_eq!(name, "small heading");
    let middle = Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    );
    let pressed = toolbar.handle_pointer(&mouse(PointerPhase::Down, middle.x, middle.y));
    assert!(pressed.taken);
    assert_eq!(pressed.action, None);
    let released = toolbar.handle_pointer(&mouse(PointerPhase::Up, middle.x, middle.y));
    assert_eq!(released.action, Some(Action::SetKind(Kind::SmallHeading)));
}

#[test]
fn each_control_shows_the_state_of_the_selection() {
    let mut toolbar = toolbar_for(PointerKind::Finger, 800.0);
    let state = ToolbarState {
        formats: Formats::BOLD.with(Formats::HIGHLIGHT),
        kind: Some(Kind::Checkbox { checked: true }),
        can_undo: true,
        can_redo: false,
    };
    assert!(toolbar.show_state(state));
    let looks: Vec<(&str, bool, bool)> = toolbar
        .control_looks()
        .into_iter()
        .filter(|(_, look)| look.on || !look.enabled)
        .map(|(name, look)| (name, look.on, look.enabled))
        .collect();
    assert_eq!(
        looks,
        [
            ("bold", true, true),
            ("highlight", true, true),
            ("checkbox", true, true),
            ("redo", false, false)
        ]
    );
    assert!(!toolbar.show_state(state));
}

#[test]
fn a_heading_control_is_on_only_while_every_block_the_selection_touches_has_its_kind() {
    let mut toolbar = toolbar_for(PointerKind::Mouse, 800.0);
    let on = |toolbar: &Toolbar| -> Vec<&str> {
        toolbar
            .control_looks()
            .into_iter()
            .filter(|(_, look)| look.on)
            .map(|(name, _)| name)
            .collect()
    };
    let state = |kind| ToolbarState {
        formats: Formats::NONE,
        kind,
        can_undo: false,
        can_redo: false,
    };
    toolbar.show_state(state(Some(Kind::LargeHeading)));
    assert_eq!(on(&toolbar), ["large heading"]);
    toolbar.show_state(state(None));
    assert_eq!(on(&toolbar), Vec::<&str>::new());
}
