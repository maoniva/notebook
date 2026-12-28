use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use geometry::{Point, Rect, Size};
use host_contract::PointerPhase;
use host_test::{TestHost, ios_state};
use interface_kit::{ControlId, DescribesControls, Role};
use notebook_app::NotebookApp;

use crate::generated_library::refuse_protected_data_folder;
use crate::timing_host::{
    FRAME_INTERVAL, click_at, control_rect, open_app, open_app_on, press_with_command,
    press_with_control, send_finger, send_mouse, settle, settle_with_the_processor_busy,
};

const CHANGES_OF_EACH_SETTING: u32 = 20;
const SETTINGS_PANE_KEY: &str = ",";
const PHONE: Size = Size::new(390.0, 844.0);
const RANDOM_SEED: u64 = 201;
const CHOICES: [TimedChoice; 2] = [
    TimedChoice {
        setting: "font",
        group: "Font",
        segments: ["EB Garamond", "System"],
    },
    TimedChoice {
        setting: "weight",
        group: "Weight",
        segments: ["Semilight", "Regular"],
    },
];
const SLIDERS: [(&str, &str); 5] = [
    ("line height", "Line height"),
    ("text width", "Note width"),
    ("paragraph spacing", "Paragraph spacing"),
    ("first line indent", "First line indent"),
    ("list item spacing", "List item spacing"),
];

struct TimedChoice {
    setting: &'static str,
    group: &'static str,
    segments: [&'static str; 2],
}

/// Times a change of each setting the notes are laid out at but the text size, as `measure-layout-settings` does.
///
/// It opens the library file at `library_file` in a 1200 by 900 window of the test host with the settings pane open.
/// It presses EB Garamond and System in turn, and Semilight and Regular, then drags each slider back and forth between
/// a quarter and three quarters of its way, 20 changes of each setting, writing `change layout setting <setting>:
/// ms=..` for each: the app's part of the pointer's event and the frame after it, in milliseconds.
///
/// It then opens the file on an iPhone's 390 by 844 app area and drags the line height with a finger, 20 changes,
/// writing `drag in sheet: ms=..` for each: the frame lays out the notes over the platform sheet that holds the
/// settings pane.
/// While that app settles, between the moves and before and after them, it keeps the processor busy in place of
/// sleeping, since a sleep lets the processor's clock fall and the next move then takes longer for the same work.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, when storage fails, when a control of the
/// settings pane never shows, or when a change draws no frame.
pub fn time_layout_settings(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    refuse_protected_data_folder(&library_file)?;
    let mut host = open_app(library_file.clone(), RANDOM_SEED)?;
    settle(&mut host);
    press_with_control(&mut host, SETTINGS_PANE_KEY);
    settle(&mut host);
    for choice in CHOICES {
        let places = [
            segment_centre(&host, choice.group, choice.segments[0])?,
            segment_centre(&host, choice.group, choice.segments[1])?,
        ];
        for place in places.iter().cycle().take(CHANGES_OF_EACH_SETTING as usize) {
            time_change(&mut host, choice.setting, out, |host| {
                click_at(host, *place);
            })?;
        }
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
    drop(host);
    time_drag_in_sheet(library_file, out)
}

fn time_drag_in_sheet(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    let mut host = open_app_on(ios_state(PHONE), library_file, RANDOM_SEED)?;
    settle_with_the_processor_busy(&mut host);
    press_with_command(&mut host, SETTINGS_PANE_KEY);
    settle_with_the_processor_busy(&mut host);
    if host.state().sheet.is_none() {
        return Err("the settings pane lies in no platform sheet".to_owned());
    }
    let slider = control_rect(&host, "Line height", |description| {
        description.role == Role::Slider && description.label == "Line height"
    })?;
    let ends = [along(slider, 0.75), along(slider, 0.25)];
    send_finger(&mut host, PointerPhase::Down, ends[1]);
    settle_with_the_processor_busy(&mut host);
    for place in ends.iter().cycle().take(CHANGES_OF_EACH_SETTING as usize) {
        let milliseconds = time_frame_after(&mut host, "line height", |host| {
            send_finger(host, PointerPhase::Move, *place);
        })?;
        settle_with_the_processor_busy(&mut host);
        writeln!(out, "drag in sheet: ms={milliseconds:.3}").map_err(|error| error.to_string())?;
    }
    send_finger(&mut host, PointerPhase::Up, ends[1]);
    settle_with_the_processor_busy(&mut host);
    Ok(())
}

fn time_change(
    host: &mut TestHost<NotebookApp>,
    setting: &str,
    out: &mut dyn Write,
    change: impl FnOnce(&mut TestHost<NotebookApp>),
) -> Result<(), String> {
    let milliseconds = time_frame_after(host, setting, change)?;
    settle(host);
    writeln!(out, "change layout setting {setting}: ms={milliseconds:.3}")
        .map_err(|error| error.to_string())
}

fn time_frame_after(
    host: &mut TestHost<NotebookApp>,
    setting: &str,
    change: impl FnOnce(&mut TestHost<NotebookApp>),
) -> Result<f64, String> {
    let started = Instant::now();
    change(host);
    host.advance_time(FRAME_INTERVAL);
    let drew_a_frame = host.refresh().is_some();
    let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
    if !drew_a_frame {
        return Err(format!("a change of the {setting} drew no frame"));
    }
    Ok(milliseconds)
}

fn group_id(host: &TestHost<NotebookApp>, label: &str) -> Result<ControlId, String> {
    host.app()
        .control_descriptions()
        .as_slice()
        .iter()
        .find(|description| description.role == Role::Group && description.label == label)
        .map(|description| description.id)
        .ok_or_else(|| format!("no group {label} shows"))
}

fn segment_centre(host: &TestHost<NotebookApp>, group: &str, label: &str) -> Result<Point, String> {
    let group = group_id(host, group)?;
    control_rect(host, label, |description| {
        description.role == Role::Segment
            && description.label == label
            && description.parent == Some(group)
    })
    .map(|rect| along(rect, 0.5))
}

const fn along(rect: Rect, share: f32) -> Point {
    Point::new(
        rect.size.width.mul_add(share, rect.origin.x),
        rect.size.height.mul_add(0.5, rect.origin.y),
    )
}
