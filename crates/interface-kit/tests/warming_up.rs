use std::cell::Cell;
use std::time::Duration;

use drawing::{DisplayItem, DisplayList};
use geometry::Size;
use host_contract::{App, HostEvent, HostEventKind, HostTime};
use interface_kit::{
    ControlId, DialogAnswer, DialogBody, DialogContent, DialogEvents, KitParts, View, column,
    dialog,
};
use reactive_values::{Reactive, derived, set_time_limit_clock};

use crate::support::drawn;
use crate::view_tree::{at, frame_at, never_kept, state, stopped_clock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Answered;

#[derive(Debug, Default)]
struct DialogShownByWarmUp {
    dialog_shown: Cell<bool>,
}

#[derive(Clone, Copy)]
struct NoProps;

fn asking(_: NoProps) -> View<Answered> {
    let content = derived("asking dialog content", || DialogContent {
        id: ControlId::new("asking dialog", 0),
        title: "Delete Note?".to_owned(),
        message: None,
        body: DialogBody::Nothing,
        buttons: Vec::new(),
    });
    dialog(
        content,
        DialogEvents {
            answered: |_: DialogAnswer| Answered,
        },
    )
}

fn root(shown: &Reactive<bool>) -> View<Answered> {
    column(())
        .named("root")
        .overlay(*shown, "asking dialog", NoProps, asking)
}

const fn no_other_events(_: &DialogShownByWarmUp, _: &HostEvent) -> Option<Answered> {
    None
}

fn outside_every_fade(list: &DisplayList) -> Vec<DisplayItem> {
    list.items()
        .iter()
        .flat_map(|item| match item {
            DisplayItem::Group(group) if group.opacity == u8::MAX => {
                outside_every_fade(&group.items)
            }
            DisplayItem::Group(_) => Vec::new(),
            other => vec![other.clone()],
        })
        .collect()
}

#[test]
fn a_dialog_a_warm_up_shows_is_drawn_whole_though_a_dialog_fades_in() {
    set_time_limit_clock(stopped_clock);
    let mut app = crate::support::kit_app_offered_its_thread_s_working_time(KitParts {
        model: DialogShownByWarmUp::default(),
        make_values: |_: &DialogShownByWarmUp| Reactive::new("dialog shown", false),
        stamp_values: |model: &DialogShownByWarmUp, shown: &Reactive<bool>| {
            shown.set(model.dialog_shown.get());
        },
        root,
        apply: |model, _| model,
        other_events: no_other_events,
        keeps_last_frame: never_kept,
    });
    app.handle_event(at(
        10,
        HostEventKind::Started(state(Size::new(400.0, 300.0), 1.0)),
    ));
    app.draw_frame(frame_at(20));

    let warmed = app
        .warm_up_display_list(
            |model| {
                model.dialog_shown.set(true);
                let long_after_it_opened = HostTime(Duration::from_secs(10));
                Some((long_after_it_opened, ()))
            },
            |model, (), _| model.dialog_shown.set(false),
        )
        .expect("the app has started");
    let after = drawn(&app.draw_frame(frame_at(30)));

    let shadows = outside_every_fade(&warmed)
        .iter()
        .filter(|item| matches!(item, DisplayItem::RoundedRectShadow(_)))
        .count();
    assert_eq!((shadows, after.items().len()), (1, 0));
}
