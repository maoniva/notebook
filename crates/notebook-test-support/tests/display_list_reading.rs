use std::path::{Path, PathBuf};
use std::rc::Rc;

use drawing::{Colour, DisplayItem, DisplayList, GlyphRun, Group, Layer};
use geometry::{Point, Rect, Scale, Scaling, Size, Turn, Vector};
use host_contract::Frame;
use host_test::TestHost;
use notebook_test_support::{PassedOver, ScriptHost, run_script, run_script_on};

use crate::other_hosts::{ChangedFrames, FrameChange, LayerCheckSwitch, WatchedHost};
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
                frame_change: None,
                changed_frames: ChangedFrames::default(),
                layer_checks: LayerCheckSwitch::Off,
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
            DisplayItem::Group(Group::new(list(vec![fill(10.0, 50.0, SELECTION)])).faded(128)),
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
    let faded = Group::new(list(vec![fill(100.0, 100.0, FOUND_WORD)])).faded(200);
    let planted = list(vec![DisplayItem::Group(
        Group::new(list(vec![DisplayItem::Group(faded)]))
            .scaled(Scaling::new(Point::new(100.0, 100.0), 0.5)),
    )]);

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
        items: list(vec![DisplayItem::Group(
            Group::new(list(vec![fill(10.0, 10.0, SELECTION)]))
                .scaled(Scaling::new(Point::new(0.0, 0.0), 2.0))
                .faded(51),
        )]),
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

#[test]
fn a_found_word_drawn_inside_a_moved_and_turned_layer_group_fails_no_found_word_drawn() {
    let layer = Layer {
        key: 1,
        content_number: 1,
        covered: Rect::new(Point::new(0.0, 0.0), Size::new(40.0, 20.0)),
    };
    let planted = list(vec![DisplayItem::Group(
        Group::new(list(vec![fill(0.0, 0.0, FOUND_WORD)]))
            .turned(Turn::new(Point::new(0.0, 0.0), 90.0))
            .moved(Vector::new(100.0, 50.0))
            .layered(layer),
    )]);

    assert_eq!(
        failure_on_planted_frame("expect no found word drawn", planted),
        Err(
            "planted.script:6: expected the found word drawn none, but the last frame drew 80 50 20 by 40"
                .to_owned()
        )
    );
}

#[test]
fn drawn_in_writes_items_inside_nested_moved_groups_where_they_show() {
    let inner = Group::new(list(vec![fill(0.0, 0.0, SELECTION)])).moved(Vector::new(5.0, 6.0));
    let planted = list(vec![DisplayItem::Group(
        Group::new(list(vec![DisplayItem::Group(inner)])).moved(Vector::new(100.0, 200.0)),
    )]);

    assert_eq!(
        failure_on_planted_frame("expect drawn in 0 0 480 by 360 nothing", planted),
        Err(
            "planted.script:6: expected drawn in 0 0 480 by 360 nothing, but the last frame drew what this line \
             says: expect drawn in 0 0 480 by 360 fill selection 105 206 40 by 20 and no others"
                .to_owned()
        )
    );
}

fn run_with_frames_changed(
    name: &str,
    steps: &str,
    change: FrameChange,
) -> Result<Option<PassedOver>, String> {
    let text = format!("{SCENE}{steps}");
    run_script_on(&script_path(name), &text, &mut |app, state, _, _| {
        let host: Box<dyn ScriptHost> = Box::new(WatchedHost {
            host: TestHost::new(app, state),
            steps: Rc::default(),
            loaded_at_each_frame: Rc::default(),
            finish_failure: None,
            drawn_image: None,
            planted_frame: None,
            frame_change: Some(change),
            changed_frames: ChangedFrames::default(),
            layer_checks: LayerCheckSwitch::Off,
        });
        Ok(Some(host))
    })
    .map_err(|failure| {
        remove_kept_library(&failure);
        let message = failure.to_string();
        let prefix = format!("{}:", script_path(name).display());
        message.strip_prefix(&prefix).unwrap_or(&message).to_owned()
    })
}

fn glyph_runs_moved_down(list: &DisplayList, down: f32) -> DisplayList {
    let mut moved = DisplayList::new();
    for item in list.items() {
        moved.push(match item {
            DisplayItem::GlyphRun(run) => DisplayItem::GlyphRun(GlyphRun {
                origin: Point::new(run.origin.x, run.origin.y + down),
                ..run.clone()
            }),
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } => DisplayItem::Clip {
                rect: *rect,
                corner_radius: *corner_radius,
                items: glyph_runs_moved_down(items, down),
            },
            DisplayItem::Group(group) => DisplayItem::Group(Group {
                items: glyph_runs_moved_down(&group.items, down),
                ..group.clone()
            }),
            other => other.clone(),
        });
    }
    moved
}

fn with_glyph_runs_moved_down(frame: &Frame, down: f32) -> Frame {
    Frame {
        display_list: glyph_runs_moved_down(&frame.display_list, down),
        ..frame.clone()
    }
}

#[test]
fn the_block_tops_the_frame_draws_pass_block_tops() {
    assert_eq!(
        run_with_frames_changed(
            "block-tops-as-drawn",
            "refresh\nexpect block tops 5715\n",
            |_, frame| frame.clone(),
        ),
        Ok(None)
    );
}

#[test]
fn the_notes_drawn_further_down_in_the_second_frame_fail_the_step_that_drew_it_before_no_drift() {
    assert_eq!(
        run_with_frames_changed(
            "notes-moved-in-the-second-frame",
            "refresh\nforce frame\nexpect no drift\n",
            |number, frame| {
                let down = if number == 2 { 3.0 } else { 0.0 };
                with_glyph_runs_moved_down(frame, down)
            },
        ),
        Err(
            "6: the app records block 1 of the frame at the block top 5715, but the frame it drew draws its glyphs \
             at the block top 5718"
                .to_owned()
        )
    );
}

fn with_a_run_of_no_recorded_block(frame: &Frame, down: f32) -> Frame {
    let mut display_list = frame.display_list.clone();
    display_list.push(DisplayItem::GlyphRun(GlyphRun {
        origin: Point::new(40.0, 100.0 + down),
        label: Some(u128::MAX),
        ..first_glyph_run(&frame.display_list).expect("the frame draws a glyph run")
    }));
    Frame {
        display_list,
        ..frame.clone()
    }
}

fn first_glyph_run(list: &DisplayList) -> Option<GlyphRun> {
    list.items().iter().find_map(|item| match item {
        DisplayItem::GlyphRun(run) => Some(run.clone()),
        DisplayItem::Clip { items, .. } => first_glyph_run(items),
        DisplayItem::Group(group) => first_glyph_run(&group.items),
        _ => None,
    })
}

#[test]
fn a_block_drawn_further_down_in_the_second_frame_with_the_records_agreeing_fails_no_drift() {
    assert_eq!(
        run_with_frames_changed(
            "a-block-moved-in-the-second-frame",
            "refresh\nforce frame\nexpect no drift\n",
            |number, frame| {
                let down = if number == 2 { 3.0 } else { 0.0 };
                with_a_run_of_no_recorded_block(frame, down)
            },
        ),
        Err(
            "7: expected no drift, but block 2 of the last frame moved 3 pixels down on screen while scrolling \
             moved the viewport 0 pixels down"
                .to_owned()
        )
    );
}

#[test]
fn notes_drawn_where_they_were_in_both_frames_show_no_drift() {
    assert_eq!(
        run_with_frames_changed(
            "notes-in-place-in-both-frames",
            "refresh\nforce frame\nexpect no drift\n",
            |_, frame| frame.clone(),
        ),
        Ok(None)
    );
}

#[test]
fn the_toolbar_scale_fails_on_a_frame_that_draws_no_toolbar() {
    let text = format!("{SCENE}refresh\nexpect toolbar scale 1 about 0 0\n");

    assert_eq!(
        failure_of("toolbar-scale-none", &text),
        "6: expected the toolbar drawn at a scale of 1.0000 about 0 0, but the last frame drew no toolbar"
    );
}
