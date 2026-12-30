use geometry::{Rect, Size};
use host_contract::{
    App, Appearance, HostEventKind, HostRequest, HostState, LaidPlatformView, NamedKey, RequestId,
    SegmentedControlContent, SegmentedControls, ServiceFailure, ServiceRequest, ServiceResult,
    SlotKey,
};
use interface_kit::{
    DescribesControls, FormSegment, KitApp, SEGMENTED_CONTROL_VERSIONS, Version,
    VersionOnEachPlatform, View, column, row, segmented_control, segmented_control_wanting,
};
use reactive_values::{Readable, derived};

use crate::support::{able_ios_host, key, labels_shown};
use crate::view_tree::{Action, Model, Values, at, frame_at, rect, started_app_on};

type TestApp = KitApp<Model, Values, Action>;

fn segments(names: [&'static str; 2]) -> Vec<FormSegment<Action>> {
    vec![
        FormSegment {
            name: names[0],
            words: "Shown",
            action: Action::Widen,
        },
        FormSegment {
            name: names[1],
            words: "Hidden",
            action: Action::HideInner,
        },
    ]
}

fn two_controls(values: &Values) -> View<Action> {
    let inner_shown = values.inner_shown;
    let chosen = derived("chosen segment", move || {
        Some(usize::from(!inner_shown.get()))
    });
    column((
        row((segmented_control(
            "first control",
            "First",
            chosen,
            segments(["first shown", "first hidden"]),
        ),)),
        row((segmented_control(
            "second control",
            "Second",
            chosen,
            segments(["second shown", "second hidden"]),
        ),)),
    ))
}

fn ours_on_the_iphone(values: &Values) -> View<Action> {
    let inner_shown = values.inner_shown;
    row((segmented_control_wanting(
        VersionOnEachPlatform {
            ios: Version::Drawn,
            ..SEGMENTED_CONTROL_VERSIONS
        },
        "first control",
        "First",
        derived("chosen segment", move || {
            Some(usize::from(!inner_shown.get()))
        }),
        segments(["first shown", "first hidden"]),
    ),))
}

fn iphone() -> HostState {
    let mut state = able_ios_host();
    state.abilities.segmented_controls = SegmentedControls::Platform;
    state
}

fn started() -> TestApp {
    let mut app = started_app_on(two_controls, iphone());
    app.draw_frame(frame_at(1));
    app
}

fn laid_at(app: &mut TestApp, millis: u64) -> Vec<LaidPlatformView> {
    app.draw_frame(frame_at(millis)).display_list.slots()
}

fn rects_at(app: &mut TestApp, millis: u64) -> Vec<Rect> {
    (laid_at(app, millis).iter())
        .map(|laid| laid.place.rect)
        .collect()
}

fn measures_asked(app: &mut TestApp) -> Vec<(RequestId, Vec<&'static str>)> {
    let mut requests = Vec::new();
    app.drain_requests(&mut requests);
    (requests.into_iter())
        .filter_map(|request| match request {
            HostRequest::Service {
                id,
                service: ServiceRequest::MeasureSegmentedControl { segments },
            } => Some((id, segments)),
            _ => None,
        })
        .collect()
}

fn answer(app: &mut TestApp, id: RequestId, result: ServiceResult) {
    app.handle_event(at(2, HostEventKind::ServiceReply { id, result }));
}

const fn measured(width: f32, height: f32) -> ServiceResult {
    ServiceResult::SegmentedControlMeasured(Size::new(width, height))
}

fn choose(app: &mut TestApp, control: SlotKey, segment: usize) {
    app.handle_event(at(
        5,
        HostEventKind::PlatformSegmentChosen { control, segment },
    ));
}

#[test]
fn a_host_with_a_segmented_control_of_its_own_is_given_a_slot_for_each_with_what_it_shows() {
    let mut app = started();

    let laid = laid_at(&mut app, 2);

    let showing = |label| SegmentedControlContent {
        label,
        segments: vec!["Shown", "Hidden"],
        chosen: Some(0),
    };
    assert_eq!(
        (laid.iter())
            .filter_map(LaidPlatformView::segmented_control_content)
            .collect::<Vec<_>>(),
        [&showing("First"), &showing("Second")]
    );
    assert!(laid.iter().all(|laid| laid.takes_presses));
    assert_ne!(laid[0].key, laid[1].key);
    assert_eq!(
        labels_shown(&app),
        ["First", "Shown", "Hidden", "Second", "Shown", "Hidden"]
    );
}

#[test]
fn a_use_that_wants_ours_on_the_iphone_has_no_slot_there_and_asks_for_no_size() {
    let mut app = started_app_on(ours_on_the_iphone, iphone());

    assert_eq!(laid_at(&mut app, 1), []);
    assert_eq!(labels_shown(&app), ["First", "Shown", "Hidden"]);
    assert_eq!(measures_asked(&mut app), []);
    assert_eq!(
        app.control_descriptions().as_slice()[0].rect,
        rect(0.0, 0.0, 144.0, 28.0)
    );
}

#[test]
fn it_is_as_large_as_ours_until_the_host_says_its_natural_size() {
    let mut app = started();
    let asked = measures_asked(&mut app);
    assert_eq!(
        asked.iter().map(|(_, words)| words).collect::<Vec<_>>(),
        [&["Shown", "Hidden"], &["Shown", "Hidden"]]
    );
    assert_eq!(
        rects_at(&mut app, 2),
        [rect(0.0, 0.0, 144.0, 28.0), rect(0.0, 28.0, 144.0, 28.0)]
    );

    answer(&mut app, asked[0].0, measured(150.0, 32.0));

    assert_eq!(
        rects_at(&mut app, 3),
        [rect(0.0, 0.0, 150.0, 32.0), rect(0.0, 32.0, 144.0, 28.0)]
    );
    assert_eq!(measures_asked(&mut app), []);
}

#[test]
fn another_text_size_or_appearance_measures_it_again_and_the_last_size_stands_meanwhile() {
    let mut app = started();
    let first = measures_asked(&mut app)[0].0;
    answer(&mut app, first, measured(150.0, 32.0));
    let mut state = iphone();

    state.preferences.body_text_size = 23;
    app.handle_event(at(3, HostEventKind::StateChanged(state.clone())));
    let for_text_size = measures_asked(&mut app);
    assert_eq!(for_text_size.len(), 2);
    assert_eq!(rects_at(&mut app, 4)[0], rect(0.0, 0.0, 150.0, 32.0));

    state.preferences.appearance = Appearance::Dark;
    app.handle_event(at(5, HostEventKind::StateChanged(state.clone())));
    let for_appearance = measures_asked(&mut app);
    assert_eq!(for_appearance.len(), 2);

    answer(&mut app, for_appearance[0].0, measured(180.0, 40.0));
    answer(&mut app, for_text_size[0].0, measured(170.0, 36.0));
    assert_eq!(rects_at(&mut app, 6)[0], rect(0.0, 0.0, 180.0, 40.0));

    state.preferences.reduce_motion = true;
    app.handle_event(at(7, HostEventKind::StateChanged(state)));
    assert_eq!(measures_asked(&mut app), []);
}

#[test]
fn a_host_that_cannot_measure_it_leaves_the_size_it_has() {
    let mut app = started();
    let first = measures_asked(&mut app)[0].0;

    answer(
        &mut app,
        first,
        ServiceResult::Failed(ServiceFailure::Unavailable),
    );

    assert_eq!(rects_at(&mut app, 3)[0], rect(0.0, 0.0, 144.0, 28.0));
}

#[test]
fn a_segment_chosen_in_one_sends_its_action_and_every_control_follows_the_value() {
    let mut app = started();
    let keys: Vec<SlotKey> = (laid_at(&mut app, 2).iter()).map(|laid| laid.key).collect();

    choose(&mut app, keys[1], 1);

    assert!(!app.values().inner_shown.get());
    let laid = laid_at(&mut app, 6);
    assert_eq!(laid.iter().map(|laid| laid.key).collect::<Vec<_>>(), keys);
    assert_eq!(
        (laid.iter())
            .filter_map(LaidPlatformView::segmented_control_content)
            .map(|content| content.chosen)
            .collect::<Vec<_>>(),
        [Some(1), Some(1)]
    );
}

#[test]
fn a_choice_in_a_control_that_is_gone_or_of_a_segment_it_has_not_sends_nothing() {
    let mut app = started();
    let first = laid_at(&mut app, 2)[0].key;

    choose(&mut app, SlotKey(1), 1);
    choose(&mut app, first, 2);

    assert!(app.values().inner_shown.get());
}

#[test]
fn it_is_one_tab_stop_whose_arrow_keys_choose_as_ours_do() {
    let mut app = started();

    key(&mut app, 3, NamedKey::Tab);
    key(&mut app, 4, NamedKey::ArrowRight);

    assert!(!app.values().inner_shown.get());
}
