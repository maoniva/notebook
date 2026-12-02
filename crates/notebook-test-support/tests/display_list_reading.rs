use std::path::{Path, PathBuf};
use std::rc::Rc;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Scale, Scaling, Size};
use host_contract::Frame;
use host_test::TestHost;
use notebook_test_support::{ScriptHost, run_script, run_script_on};

use crate::other_hosts::WatchedHost;
use crate::support::remove_kept_library;

const SCENE: &str = "library small
host linux desktop
app area 480 by 360
launched at 2026-09-21 14:13:20
";

fn script_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("scripts/{name}.script"))
}

fn failure_of(name: &str, text: &str) -> String {
    let path = script_path(name);
    let failure = run_script(&path, text).expect_err("the script fails");
    remove_kept_library(&failure);
    let message = failure.to_string();
    let prefix = format!("{}:", path.display());
    message
        .strip_prefix(&prefix)
        .unwrap_or_else(|| panic!("the failure {message:?} names the file"))
        .to_owned()
}

#[test]
fn drawn_in_fails_by_writing_what_was_drawn_there_as_the_line_would_be() {
    let text = format!("{SCENE}refresh\nexpect drawn in 0 0 10 by 10 fill ink 0 0 10 by 10\n");

    assert_eq!(
        failure_of("drawn-in-wrong-fill", &text),
        "6: expected drawn in 0 0 10 by 10 fill ink 0 0 10 by 10, but the last frame drew what this line says: \
         expect drawn in 0 0 10 by 10 fill paper 0 0 480 by 360 and no others"
    );
}

#[test]
fn drawn_in_passes_when_what_it_lists_is_drawn_there_in_order_among_others() {
    let text = format!(
        "{SCENE}refresh\nexpect drawn in 0 0 120 by 20 text ink 50.56 2.05 47.98 by 16.67 \"Inter Italic\" size 17 \
         baseline 15, fill ink 52 9 46.58 by 1\n"
    );

    assert_eq!(
        run_script(&script_path("drawn-in-among-others"), &text),
        Ok(())
    );
}

#[test]
fn drawn_in_with_no_others_fails_when_more_is_drawn_there() {
    let text = format!(
        "{SCENE}refresh\nexpect drawn in 50 9 10 by 1 fill ink 52 9 46.58 by 1 and no others\n"
    );

    assert_eq!(
        failure_of("drawn-in-and-others", &text),
        "6: expected drawn in 50 9 10 by 1 fill ink 52 9 46.58 by 1 and no others, but the last frame drew what \
         this line says: expect drawn in 50 9 10 by 1 fill paper 0 0 480 by 360, text ink 50.56 2.05 47.98 by 16.67 \
         \"Inter Italic\" size 17 baseline 15, fill ink 52 9 46.58 by 1 and no others"
    );
}

const SELECTION: Colour = Colour::opaque(199, 220, 250);
const FOUND_WORD: Colour = Colour::opaque(255, 237, 164);

const fn fill(x: f32, y: f32, colour: Colour) -> DisplayItem {
    DisplayItem::FillRect {
        rect: Rect::new(Point::new(x, y), Size::new(40.0, 20.0)),
        colour,
    }
}

fn list(items: Vec<DisplayItem>) -> DisplayList {
    let mut list = DisplayList::new();
    for item in items {
        list.push(item);
    }
    list
}

fn failure_on_planted_frame(step: &str, display_list: DisplayList) -> Result<(), String> {
    let text = format!("{SCENE}refresh\n{step}\n");
    let frame = Frame {
        size: Size::new(480.0, 360.0),
        scale: Scale(1.0),
        display_list,
        paste_control: None,
        over_selection: DisplayList::new(),
    };
    let planted = Some(frame);
    run_script_on(
        Path::new("planted.script"),
        &text,
        &mut |app, state, _, _| {
            let host: Box<dyn ScriptHost> = Box::new(WatchedHost {
                host: TestHost::new(app, state),
                steps: Rc::default(),
                loaded_at_each_frame: Rc::default(),
                finish_failure: None,
                drawn_image: None,
                planted_frame: planted.clone(),
            });
            Ok(Some(host))
        },
    )
    .map(|passed_over| assert_eq!(passed_over, None))
    .map_err(|failure| {
        remove_kept_library(&failure);
        failure.to_string()
    })
}

#[test]
fn a_selection_drawn_inside_a_clip_and_a_fade_fails_no_selection_drawn() {
    let planted = list(vec![DisplayItem::Clip {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(200.0, 100.0)),
        corner_radius: 0.0,
        items: list(vec![
            fill(10.0, 10.0, SELECTION),
            DisplayItem::Faded {
                opacity: 128,
                items: list(vec![fill(10.0, 50.0, SELECTION)]),
            },
            fill(300.0, 10.0, SELECTION),
        ]),
    }]);

    assert_eq!(
        failure_on_planted_frame("expect no selection drawn", planted),
        Err(
            "planted.script:6: expected the selection drawn none, but the last frame drew 10 10 40 by 20, 10 50 40 \
             by 20"
                .to_owned()
        )
    );
}

#[test]
fn a_found_word_drawn_inside_a_scaling_fails_no_found_word_drawn() {
    let planted = list(vec![DisplayItem::Scaled {
        scaling: Scaling::new(Point::new(100.0, 100.0), 0.5),
        items: list(vec![DisplayItem::Faded {
            opacity: 200,
            items: list(vec![fill(100.0, 100.0, FOUND_WORD)]),
        }]),
    }]);

    assert_eq!(
        failure_on_planted_frame("expect no found word drawn", planted),
        Err(
            "planted.script:6: expected the found word drawn none, but the last frame drew 100 100 20 by 10"
                .to_owned()
        )
    );
}

#[test]
fn drawn_in_writes_items_inside_clips_fades_and_scalings_as_they_show() {
    let planted = list(vec![DisplayItem::Clip {
        rect: Rect::new(Point::new(0.0, 0.0), Size::new(30.0, 100.0)),
        corner_radius: 4.0,
        items: list(vec![DisplayItem::Scaled {
            scaling: Scaling::new(Point::new(0.0, 0.0), 2.0),
            items: list(vec![DisplayItem::Faded {
                opacity: 51,
                items: list(vec![fill(10.0, 10.0, SELECTION)]),
            }]),
        }]),
    }]);

    assert_eq!(
        failure_on_planted_frame("expect drawn in 0 0 480 by 360 nothing", planted),
        Err(
            "planted.script:6: expected drawn in 0 0 480 by 360 nothing, but the last frame drew what this line \
             says: expect drawn in 0 0 480 by 360 fill #c7dcfa33 20 20 10 by 40 and no others"
                .to_owned()
        )
    );
}
