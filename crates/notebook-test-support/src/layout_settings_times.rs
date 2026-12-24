use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use geometry::{Point, Rect};
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use host_test::TestHost;
use interface_kit::Role;
use notebook_app::NotebookApp;

use crate::generated_library::refuse_protected_data_folder;
use crate::timing_host::{
    FRAME_INTERVAL, click_at, control_rect, open_app, press_with_control, settle,
};

const CHANGES_OF_EACH_SETTING: u32 = 20;
const SETTINGS_PANE_KEY: &str = ",";
const RANDOM_SEED: u64 = 201;
const SLIDERS: [(&str, &str); 5] = [
    ("line height", "Line height"),
    ("note width", "Note width"),
    ("paragraph spacing", "Paragraph spacing"),
    ("first line indent", "First line indent"),
    ("list item spacing", "List item spacing"),
];

/// Times a change of each setting the notes are laid out at but the text size, as `measure-layout-settings` does.
///
/// It opens the library file at `library_file` in a 1200 by 900 window of the test host with the settings pane open.
/// It presses Semilight and Regular in turn, then drags each slider back and forth between a quarter and three quarters
/// of its way, 20 changes of each setting, writing `change layout setting <setting>: ms=..` for each: the app's part
/// of the pointer's event and the frame after it, in milliseconds.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, when storage fails, when a control of the
/// settings pane never shows, or when a change draws no frame.
pub fn time_layout_settings(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    refuse_protected_data_folder(&library_file)?;
    let mut host = open_app(library_file, RANDOM_SEED)?;
    settle(&mut host);
    press_with_control(&mut host, SETTINGS_PANE_KEY);
    settle(&mut host);
    let weights = [
        control_centre(&host, Role::Segment, "Semilight")?,
        control_centre(&host, Role::Segment, "Regular")?,
    ];
    for weight in weights
        .iter()
        .cycle()
        .take(CHANGES_OF_EACH_SETTING as usize)
    {
        time_change(&mut host, "weight", out, |host| click_at(host, *weight))?;
    }
    for (setting, label) in SLIDERS {
        let slider = control_rect(&host, label, |description| {
            description.role == Role::Slider && description.label == label
        })?;
        let ends = [along(slider, 0.75), along(slider, 0.25)];
        send_mouse(&mut host, PointerPhase::Down, ends[1]);
        settle(&mut host);
        for place in ends.iter().cycle().take(CHANGES_OF_EACH_SETTING as usize) {
            time_change(&mut host, setting, out, |host| {
                send_mouse(host, PointerPhase::Move, *place);
            })?;
        }
        send_mouse(&mut host, PointerPhase::Up, ends[1]);
        settle(&mut host);
    }
    Ok(())
}

fn time_change(
    host: &mut TestHost<NotebookApp>,
    setting: &str,
    out: &mut dyn Write,
    change: impl FnOnce(&mut TestHost<NotebookApp>),
) -> Result<(), String> {
    let started = Instant::now();
    change(host);
    host.advance_time(FRAME_INTERVAL);
    let drew_a_frame = host.refresh().is_some();
    let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
    if !drew_a_frame {
        return Err(format!("a change of the {setting} drew no frame"));
    }
    settle(host);
    writeln!(out, "change layout setting {setting}: ms={milliseconds:.3}")
        .map_err(|error| error.to_string())
}

fn control_centre(host: &TestHost<NotebookApp>, role: Role, label: &str) -> Result<Point, String> {
    control_rect(host, label, |description| {
        description.role == role && description.label == label
    })
    .map(|rect| along(rect, 0.5))
}

const fn along(rect: Rect, share: f32) -> Point {
    Point::new(
        rect.size.width.mul_add(share, rect.origin.x),
        rect.size.height.mul_add(0.5, rect.origin.y),
    )
}

fn send_mouse(host: &mut TestHost<NotebookApp>, phase: PointerPhase, position: Point) {
    host.send_pointer(PointerEvent {
        pointer: PointerId(0),
        kind: PointerKind::Mouse,
        phase,
        position,
        button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
        modifiers: Modifiers::NONE,
    });
}
