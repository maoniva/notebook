use geometry::{Size, Vector};
use host_contract::{App, HostEvent, HostEventKind, PointerPhase};
use interface_kit::{
    KitApp, KitParts, ListRows, OverlayOfViews, RevealPace, RowReveal, View, column, list,
};
use reactive_values::{CheckSwitch, Reactive, set_check_switch, set_time_limit_clock};

use crate::scrolled_list::{LOOK, NoProps, TestRow, plain_row};
use crate::scrolled_views::{Drawn, drawn};
use crate::support::{WHOLE_AREA, mouse};
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealAction {
    RevealRow20,
    AddRows,
}

pub struct RevealModel {
    count: u64,
    reveal: Option<RowReveal>,
}

#[derive(Clone, Copy)]
pub struct RevealValues {
    rows: Reactive<Vec<TestRow>>,
    reveal: Reactive<Option<RowReveal>>,
}

fn rows_of(model: &RevealModel) -> Vec<TestRow> {
    (1..=model.count).map(|key| TestRow { key }).collect()
}

fn reveal_values(model: &RevealModel) -> RevealValues {
    RevealValues {
        rows: Reactive::new("rows", rows_of(model)),
        reveal: Reactive::new("revealed row", model.reveal),
    }
}

fn stamp_reveal(model: &RevealModel, values: &RevealValues) {
    values.rows.set(rows_of(model));
    values.reveal.set(model.reveal);
}

const ROW_20: RowReveal = RowReveal {
    key: 20,
    asked: 1,
    pace: RevealPace::Eased,
};

const fn apply_reveal(mut model: RevealModel, action: RevealAction) -> RevealModel {
    match action {
        RevealAction::RevealRow20 => model.reveal = Some(ROW_20),
        RevealAction::AddRows => model.count = 30,
    }
    model
}

fn reveal_on_a_press(_: &RevealModel, event: &HostEvent) -> Option<RevealAction> {
    match &event.kind {
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Down => {
            Some(RevealAction::RevealRow20)
        }
        HostEventKind::Pointer(pointer) if pointer.phase == PointerPhase::Up => {
            Some(RevealAction::AddRows)
        }
        _ => None,
    }
}

fn revealing_list(values: &RevealValues) -> View<RevealAction> {
    list(
        "rows",
        values.rows,
        ListRows {
            key_of: |row| row.key,
            props: NoProps,
            set_up: plain_row,
            on_press: None,
            on_menu: None,
        },
        LOOK,
    )
    .revealed_row(values.reveal)
}

fn overlay_with_a_revealing_list(values: RevealValues) -> View<RevealAction> {
    revealing_list(&values).style(WHOLE_AREA)
}

fn page_with_a_revealing_list_in_an_overlay(values: &RevealValues) -> View<RevealAction> {
    column(()).overlay_of_views(
        values.rows.map(|rows| !rows.is_empty()),
        "overlay with a list",
        *values,
        OverlayOfViews {
            set_up: overlay_with_a_revealing_list,
            close: RevealAction::AddRows,
        },
    )
}

fn revealing_app(
    root: fn(&RevealValues) -> View<RevealAction>,
    model: RevealModel,
) -> KitApp<RevealModel, RevealValues, RevealAction> {
    set_time_limit_clock(stopped_clock);
    set_check_switch(CheckSwitch::On);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model,
        make_values: reveal_values,
        stamp_values: stamp_reveal,
        root,
        apply: apply_reveal,
        other_events: reveal_on_a_press,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        0,
        HostEventKind::Started(state(Size::new(260.0, 300.0), 1.0)),
    ));
    app
}

fn content_layer_offset(frame: &host_contract::Frame) -> Option<Vector> {
    drawn(frame).into_iter().find_map(|drawn| match drawn {
        Drawn::Layer(offset) => Some(offset),
        _ => None,
    })
}

#[test]
fn a_row_asked_to_be_revealed_before_it_is_among_the_rows_is_revealed_once_it_is() {
    let mut app = revealing_app(
        revealing_list,
        RevealModel {
            count: 10,
            reveal: None,
        },
    );
    app.draw_frame(frame_at(0));

    app.handle_event(at(
        10,
        HostEventKind::Pointer(mouse(PointerPhase::Down, 250.0, 290.0)),
    ));
    app.draw_frame(frame_at(20));
    app.handle_event(at(
        30,
        HostEventKind::Pointer(mouse(PointerPhase::Up, 250.0, 290.0)),
    ));
    app.draw_frame(frame_at(40));
    let frame = app.draw_frame(frame_at(1_000));

    assert_eq!(content_layer_offset(&frame), Some(Vector::new(0.0, -870.0)));
}

#[test]
fn a_row_asked_to_be_revealed_when_the_app_starts_is_revealed() {
    let mut app = revealing_app(
        revealing_list,
        RevealModel {
            count: 30,
            reveal: Some(ROW_20),
        },
    );
    app.draw_frame(frame_at(0));
    app.draw_frame(frame_at(20));
    let frame = app.draw_frame(frame_at(1_000));

    assert_eq!(content_layer_offset(&frame), Some(Vector::new(0.0, -870.0)));
}

#[test]
fn a_row_asked_to_be_revealed_at_once_is_in_view_in_the_next_frame() {
    let mut app = revealing_app(
        revealing_list,
        RevealModel {
            count: 30,
            reveal: Some(RowReveal {
                pace: RevealPace::AtOnce,
                ..ROW_20
            }),
        },
    );
    app.draw_frame(frame_at(0));
    let frame = app.draw_frame(frame_at(1));

    assert_eq!(content_layer_offset(&frame), Some(Vector::new(0.0, -870.0)));
}

#[test]
fn a_row_asked_to_be_revealed_in_a_list_in_an_overlay_of_views_is_revealed() {
    let mut app = revealing_app(
        page_with_a_revealing_list_in_an_overlay,
        RevealModel {
            count: 30,
            reveal: Some(ROW_20),
        },
    );
    app.draw_frame(frame_at(0));
    app.draw_frame(frame_at(20));
    let frame = app.draw_frame(frame_at(1_000));

    assert_eq!(content_layer_offset(&frame), Some(Vector::new(0.0, -870.0)));
}
