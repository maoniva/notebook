use geometry::{Point, Rect, Size};
use interface_kit::{
    Button, ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates,
    Letters, Role, Row, RowItem, Theme,
};
use text_layout::{Fonts, TextStyle};

const TOOLBAR: ControlId = ControlId::new("toolbar", 0);

fn bold_and_headings_row(fonts: &mut Fonts) -> Row {
    let theme = Theme::LIGHT;
    let bold = Letters {
        text: "B",
        style: TextStyle::BOLD,
    };
    let mut row = Row::of_items(
        vec![
            RowItem::Control(Button::lettered(fonts, "Bold", bold, &theme)),
            RowItem::Divider,
            RowItem::Control(Button::segment(fonts, "Large Heading", "T1", &theme)),
            RowItem::Control(Button::segment(fonts, "Small Heading", "T2", &theme)),
        ],
        theme,
    );
    row.place_at(Point::new(100.0, 50.0));
    row
}

#[test]
fn a_control_of_a_row_is_described_by_its_role_its_label_its_place_and_its_states() {
    let mut row = bold_and_headings_row(&mut Fonts::bundled());
    row.set_enabled(0, false);
    row.set_on(2, true);
    let bold = row.control_description(0, ControlId::new("toolbar", 4), Some(TOOLBAR));
    assert_eq!(
        bold,
        Some(ControlDescription {
            id: ControlId::new("toolbar", 4),
            parent: Some(TOOLBAR),
            role: Role::Button,
            label: "Bold".to_owned(),
            value: None,
            rect: Rect::new(Point::new(105.0, 55.0), Size::new(26.0, 26.0)),
            states: ControlStates::NONE.with(ControlState::Disabled),
            place_in_set: None,
            problem: None,
        })
    );
    let small_heading = row
        .control_description(2, ControlId::new("toolbar", 9), Some(TOOLBAR))
        .unwrap();
    assert_eq!(
        (small_heading.role, small_heading.label.as_str()),
        (Role::Segment, "Small Heading")
    );
    assert_eq!(
        small_heading.states,
        ControlStates::NONE.with(ControlState::On)
    );
    assert_eq!(
        row.control_description(3, ControlId::new("toolbar", 10), None),
        None
    );
}

#[test]
fn a_control_scrolled_partly_out_of_its_row_is_described_by_what_shows_and_one_scrolled_wholly_out_by_nothing()
 {
    let mut row = bold_and_headings_row(&mut Fonts::bundled());
    row.set_width(Some(60.0));
    let rect = |row: &Row, index| {
        row.control_description(index, ControlId::new("toolbar", 1), None)
            .unwrap()
            .rect
    };
    assert_eq!(
        rect(&row, 1),
        Rect::new(Point::new(145.0, 55.0), Size::new(15.0, 26.0))
    );
    row.set_scroll_offset(80.0);
    assert_eq!(
        rect(&row, 0),
        Rect::new(Point::new(100.0, 55.0), Size::new(0.0, 26.0))
    );
}

#[test]
fn a_button_that_opens_a_menu_is_a_menu_button_and_one_in_a_menu_is_a_menu_item() {
    let row = Row::new(
        vec![
            Button::plus("More").opening_menu(),
            Button::plus("Open Edit Menu").as_menu_item(),
        ],
        Theme::LIGHT,
    );
    let role = |index| {
        row.control_description(index, ControlId::new("toolbar", 1), None)
            .unwrap()
            .role
    };
    assert_eq!((role(0), role(1)), (Role::MenuButton, Role::MenuItem));
}

#[test]
fn the_descriptions_refuse_a_control_without_a_label_and_say_which_it_was() {
    let mut descriptions = ControlDescriptions::default();
    let unlabelled = Row::new(vec![Button::plus("")], Theme::LIGHT)
        .control_description(0, ControlId::new("new note", 0), None)
        .unwrap();
    let labelled = Row::new(vec![Button::plus("New Note")], Theme::LIGHT)
        .control_description(0, ControlId::new("new note", 1), None)
        .unwrap();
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
