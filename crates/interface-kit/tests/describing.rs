use geometry::{Point, Rect, Size};
use interface_kit::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
};

#[test]
fn the_descriptions_refuse_a_control_without_a_label_and_say_which_it_was() {
    let mut descriptions = ControlDescriptions::default();
    let unlabelled = described(ControlId::new("new note", 0), "");
    let labelled = described(ControlId::new("new note", 1), "New Note");
    descriptions.push(unlabelled);
    descriptions.push(labelled.clone());
    assert_eq!(descriptions.as_slice(), [labelled]);
    assert_eq!(descriptions.unlabelled(), [ControlId::new("new note", 0)]);
}

fn described(id: ControlId, label: &str) -> ControlDescription {
    ControlDescription {
        id,
        parent: None,
        role: Role::Button,
        label: label.to_owned(),
        value: None,
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 10.0)),
        states: ControlStates::NONE,
        place_in_set: None,
        steps: None,
        problem: None,
    }
}

#[test]
fn descriptions_appended_keep_the_controls_refused_for_an_empty_label() {
    let mut own = ControlDescriptions::default();
    own.push(described(ControlId::new("search field", 0), "Search"));
    own.push(described(ControlId::new("unnamed", 0), ""));
    let mut every = ControlDescriptions::default();

    every.append(own);

    assert_eq!(every.unlabelled(), &[ControlId::new("unnamed", 0)]);
    assert_eq!(every.as_slice().len(), 1);
}

#[test]
fn an_edit_of_the_descriptions_marks_the_focused_control() {
    let mut descriptions = ControlDescriptions::default();
    descriptions.push(described(ControlId::new("search field", 0), "Search"));

    descriptions.edit(|description| {
        description.states = description.states.with(ControlState::Focused);
    });

    assert_eq!(
        descriptions.as_slice()[0].states,
        ControlStates::NONE.with(ControlState::Focused)
    );
}
