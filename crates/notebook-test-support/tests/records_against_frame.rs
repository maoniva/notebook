use std::path::{Path, PathBuf};
use std::rc::Rc;

use drawing::{Colour, DisplayItem, DisplayList, GlyphRun, Group};
use geometry::{Point, Rect};
use host_contract::Frame;
use host_test::TestHost;
use notebook_test_support::{ScriptHost, run_script_on};

use crate::other_hosts::{ChangedFrames, FrameChange, WatchedHost};
use crate::support::remove_kept_library;

const SMALL_LIBRARY: &str = "library small
host linux desktop
app area 480 by 360
launched at 2026-09-21 14:13:20
";

const INK: Colour = Colour::opaque(55, 52, 44);
const PAPER: Colour = Colour::opaque(255, 254, 252);

fn script_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("scripts/{name}.script"))
}

fn run_with_frames_changed(name: &str, text: &str, change: FrameChange) -> Result<(), String> {
    run_giving_changed_frames(name, text, change, false)
}

pub fn run_giving_changed_frames(
    name: &str,
    text: &str,
    change: FrameChange,
    checks_layers: bool,
) -> Result<(), String> {
    run_script_on(&script_path(name), text, &mut |app, state, _, _| {
        let host: Box<dyn ScriptHost> = Box::new(WatchedHost {
            host: TestHost::new(app, state),
            steps: Rc::default(),
            loaded_at_each_frame: Rc::default(),
            finish_failure: None,
            drawn_image: None,
            planted_frame: None,
            frame_change: Some(change),
            changed_frames: ChangedFrames {
                checks_layers,
                ..ChangedFrames::default()
            },
        });
        Ok(Some(host))
    })
    .map(|_| ())
    .map_err(|failure| {
        remove_kept_library(&failure);
        let message = failure.to_string();
        let prefix = format!("{}:", script_path(name).display());
        message.strip_prefix(&prefix).unwrap_or(&message).to_owned()
    })
}

fn items_changed(
    list: &DisplayList,
    change: fn(&DisplayItem) -> Option<DisplayItem>,
) -> DisplayList {
    let mut changed = DisplayList::new();
    for item in list.items() {
        let kept = match item {
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } => Some(DisplayItem::Clip {
                rect: *rect,
                corner_radius: *corner_radius,
                items: items_changed(items, change),
            }),
            DisplayItem::Group(group) => Some(DisplayItem::Group(Group {
                items: items_changed(&group.items, change),
                ..group.clone()
            })),
            other => change(other),
        };
        if let Some(kept) = kept {
            changed.push(kept);
        }
    }
    changed
}

pub fn frame_changed(frame: &Frame, change: fn(&DisplayItem) -> Option<DisplayItem>) -> Frame {
    Frame {
        display_list: items_changed(&frame.display_list, change),
        ..frame.clone()
    }
}

fn moved(rect: Rect, right: f32, down: f32) -> Rect {
    Rect::new(
        Point::new(rect.origin.x + right, rect.origin.y + down),
        rect.size,
    )
}

#[test]
fn glyph_runs_one_pixel_below_their_block_tops_fail_the_refresh_that_drew_them() {
    let text = format!("{SMALL_LIBRARY}refresh\nexpect block tops 5715\n");

    assert_eq!(
        run_with_frames_changed("block-tops-one-pixel-off", &text, |_, frame| {
            frame_changed(frame, |item| match item {
                DisplayItem::GlyphRun(run) => Some(DisplayItem::GlyphRun(GlyphRun {
                    origin: Point::new(run.origin.x, run.origin.y + 1.0),
                    ..run.clone()
                })),
                other => Some(other.clone()),
            })
        }),
        Err(
            "5: the app records block 1 of the frame at the block top 5715, but the frame it drew draws its glyphs \
             at the block top 5716"
                .to_owned()
        )
    );
}

#[test]
fn a_caret_filled_a_pixel_right_of_its_record_fails_the_refresh_that_drew_it() {
    let text = format!("{SMALL_LIBRARY}window gains focus\nrefresh\n");

    assert_eq!(
        run_with_frames_changed("caret-one-pixel-off", &text, |_, frame| {
            frame_changed(frame, |item| match item {
                DisplayItem::FillRect { rect, colour }
                    if *colour == INK && rect.size.width < rect.size.height =>
                {
                    Some(DisplayItem::FillRect {
                        rect: moved(*rect, 1.0, 0.0),
                        colour: *colour,
                    })
                }
                other => Some(other.clone()),
            })
        }),
        Err(
            "6: the app records the caret at 401 126 2 by 26, but the frame it drew fills a caret in the ink at 402 \
             126 2 by 26"
                .to_owned()
        )
    );
}

const TOOLBAR_SHOWN: &str = "library small
host linux desktop
app area 800 by 600
launched at 2026-09-21 14:13:20

window gains focus
refresh
press at 100 100
move pointer to 300 200
release at 300 200
refresh
";

#[test]
fn a_toolbar_filled_apart_from_its_shadow_fails_the_refresh_that_drew_it() {
    assert_eq!(
        run_with_frames_changed("toolbar-apart-from-its-shadow", TOOLBAR_SHOWN, |_, frame| {
            frame_changed(frame, |item| match item {
                DisplayItem::FillRoundedRect {
                    rect,
                    corner_radius,
                    colour,
                } => Some(DisplayItem::FillRoundedRect {
                    rect: moved(*rect, 0.0, 1.0),
                    corner_radius: *corner_radius,
                    colour: *colour,
                }),
                other => Some(other.clone()),
            })
        }),
        Err(
            "11: the app records the toolbar at 237 54 326 by 36, but the frame it drew draws a rounded rectangle with its \
             shadow nowhere"
                .to_owned()
        )
    );
}

#[test]
fn a_toolbar_drawn_without_its_controls_fails_the_refresh_that_drew_it() {
    assert_eq!(
        run_with_frames_changed("toolbar-without-its-controls", TOOLBAR_SHOWN, |_, frame| {
            frame_changed(frame, |item| match item {
                DisplayItem::StrokePath { .. } => None,
                DisplayItem::GlyphRun(run) if run.label.is_none() => None,
                other => Some(other.clone()),
            })
        }),
        Err(
            "11: the app records the toolbar's control for \"list\" at 242 59 26 by 26, but the frame it drew draws \
             nothing inside it"
                .to_owned()
        )
    );
}

fn paper_fills_moved_right(frame: &Frame) -> Frame {
    frame_changed(frame, |item| match item {
        DisplayItem::FillRect { rect, colour } if *colour == PAPER => Some(DisplayItem::FillRect {
            rect: moved(*rect, 1.0, 0.0),
            colour: *colour,
        }),
        other => Some(other.clone()),
    })
}

#[test]
fn a_notes_sidebar_filled_a_pixel_right_of_its_place_fails_the_refresh_that_drew_it() {
    let text = "library small
host linux desktop
app area 1200 by 800
launched at 2026-11-22 09:00:00
sidebars at first launch of the app

refresh
";

    assert_eq!(
        run_with_frames_changed("notes-sidebar-one-pixel-off", text, |_, frame| {
            paper_fills_moved_right(frame)
        }),
        Err(
            "7: the app records the notes sidebar shown at 0 0 250 by 800, which it lays out at 0 0 250 by 800, but the \
             frame it drew fills the paper as tall as it at 1 0 1200 by 800, 1 0 250 by 800"
                .to_owned()
        )
    );
}

#[test]
fn a_strip_filled_a_pixel_right_of_its_offset_fails_the_refresh_that_drew_it() {
    let text = "library small
host ios
app area 400 by 800
launched at 2026-11-22 09:00:00

refresh
finger pans 300 pixels right at 50 400
wait 100 ms
refresh
";

    assert_eq!(
        run_with_frames_changed("strip-one-pixel-off", text, |number, frame| {
            if number == 1 {
                frame.clone()
            } else {
                paper_fills_moved_right(frame)
            }
        }),
        Err(
            "9: the app records the strip at 348.16, which lays the notes sidebar out at -51.84 0 400 by 800, but the \
             frame it drew fills the paper as tall as it at 1 0 400 by 800, -51 0 400 by 800"
                .to_owned()
        )
    );
}
