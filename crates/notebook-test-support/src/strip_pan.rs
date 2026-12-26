use std::path::Path;
use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameSize};
use geometry::{Insets, Point, Scale, Size, whole_pixels_covering, whole_pixels_u16};
use host_contract::{Frame, PointerPhase};
use host_shared::FrameLog;
use host_test::{TestHost, ios_state};
use notebook_app::NotebookApp;
use notebook_model::Time;
use notebook_store_sqlite::start_storage_thread;

use crate::generated_library::refuse_protected_data_folder;
use crate::timing_host::{FRAME_INTERVAL, send_finger};

const IPHONE_SCREEN: Size = Size::new(393.0, 852.0);
const IPHONE_SCALE: Scale = Scale(3.0);
const IPHONE_COVERED: Insets = Insets {
    top: 59.0,
    bottom: 34.0,
    ..Insets::ZERO
};
const LAUNCHED_AT: Time = Time::from_unix_millis(1_798_189_200_000);
const NEW_IDS_SEED: u64 = 1;
const PAN_HEIGHT: f32 = 400.0;
const PAN_NEAR_THE_LEADING_EDGE: f32 = 59.0;
const PAN_NEAR_THE_TRAILING_EDGE: f32 = 334.0;
const MOVES_OF_A_PAN: u16 = 40;
const MOST_FRAMES_TO_SETTLE: u32 = 2000;

/// The line written to the frame log just before the frames of the pans that are measured.
pub const SCENARIO_STARTED: &str = "scenario started";
/// The line written to the frame log just after the frames of the pans that are measured.
pub const SCENARIO_STOPPED: &str = "scenario stopped";

/// Draws one frame, given as its display list, its scale and its size in device pixels, and waits until it is drawn.
pub type DrawFrame<'draw> = dyn FnMut(&DisplayList, Scale, FrameSize) -> Result<(), String> + 'draw;

/// Pans the strip of the app on `library_file` with a finger, to the notes sidebar and back and to the info sidebar and
/// back.
///
/// It runs on the test host as an iPhone of 393 by 852 points at a scale of 3, since the Linux program passes no
/// touches. Each frame is drawn by `draw_frame` and written to `frame_log` as a host does, with the app's part and the drawing.
/// The four pans are run once and then `passes` times, and the frames of those passes lie between the lines
/// [`SCENARIO_STARTED`] and [`SCENARIO_STOPPED`]; those before them open the app and pan once, so that the graphics card
/// has compiled what it needs.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, storage fails, a frame is not drawn, the app never
/// comes to rest, or a pan did not take the strip to the sidebar.
pub fn draw_strip_pans(
    library_file: &Path,
    passes: u16,
    draw_frame: &mut DrawFrame<'_>,
    frame_log: &mut FrameLog,
) -> Result<(), String> {
    refuse_protected_data_folder(library_file)?;
    let mut drawing = PanDrawing {
        draw_frame,
        frame_log,
    };
    let mut host = open_on_an_iphone(library_file)?;
    drawing.draw_until_rest(&mut host)?;
    pan_to_each_sidebar_and_back(&mut drawing, &mut host)?;
    drawing.frame_log.happening(SCENARIO_STARTED, "");
    for _ in 0..passes {
        pan_to_each_sidebar_and_back(&mut drawing, &mut host)?;
    }
    drawing.frame_log.happening(SCENARIO_STOPPED, "");
    Ok(())
}

fn open_on_an_iphone(library_file: &Path) -> Result<TestHost<NotebookApp>, String> {
    let mut state = ios_state(IPHONE_SCREEN);
    state.area.scale = IPHONE_SCALE;
    state.area.covered = IPHONE_COVERED;
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let app = NotebookApp::new(storage, library_file.to_owned(), LAUNCHED_AT, NEW_IDS_SEED);
    Ok(TestHost::new(app, state))
}

struct PanDrawing<'run> {
    draw_frame: &'run mut DrawFrame<'run>,
    frame_log: &'run mut FrameLog,
}

impl PanDrawing<'_> {
    fn draw(&mut self, frame: &Frame, started: Instant) -> Result<(), String> {
        let app_done = Instant::now();
        (self.draw_frame)(&frame.display_list, frame.scale, device_size(frame))?;
        self.frame_log.frame_presented(started, app_done);
        Ok(())
    }

    fn refresh(
        &mut self,
        host: &mut TestHost<NotebookApp>,
        input: impl FnOnce(&mut TestHost<NotebookApp>),
    ) -> Result<bool, String> {
        host.pass_thread_wakes();
        host.advance_time(FRAME_INTERVAL);
        let started = Instant::now();
        input(host);
        let Some(frame) = host.refresh() else {
            return Ok(false);
        };
        self.draw(frame, started)?;
        Ok(true)
    }

    fn draw_until_rest(&mut self, host: &mut TestHost<NotebookApp>) -> Result<(), String> {
        for _ in 0..MOST_FRAMES_TO_SETTLE {
            std::thread::sleep(Duration::from_millis(1));
            host.answer_key_store_requests();
            if !self.refresh(host, |_| {})? && host.app().viewport_anchor().is_some() {
                return Ok(());
            }
        }
        Err(format!(
            "the app did not come to rest in {MOST_FRAMES_TO_SETTLE} frames"
        ))
    }
}

fn device_size(frame: &Frame) -> FrameSize {
    let device_pixels =
        |length: f32| whole_pixels_u16(whole_pixels_covering(length * frame.scale.0));
    FrameSize {
        width: device_pixels(frame.size.width),
        height: device_pixels(frame.size.height),
    }
}

fn pan_to_each_sidebar_and_back(
    drawing: &mut PanDrawing<'_>,
    host: &mut TestHost<NotebookApp>,
) -> Result<(), String> {
    let rightwards = Pan {
        from: PAN_NEAR_THE_LEADING_EDGE,
        to: PAN_NEAR_THE_TRAILING_EDGE,
    };
    let leftwards = Pan {
        from: PAN_NEAR_THE_TRAILING_EDGE,
        to: PAN_NEAR_THE_LEADING_EDGE,
    };
    for (across, comes_to_rest_at) in [
        (rightwards, StripRest::NotesSidebar),
        (leftwards, StripRest::NotebookView),
        (leftwards, StripRest::InfoSidebar),
        (rightwards, StripRest::NotebookView),
    ] {
        pan(drawing, host, across)?;
        let offset = host.app().strip_offset().unwrap_or_default();
        if StripRest::at(offset) != comes_to_rest_at {
            return Err(format!(
                "a pan to {comes_to_rest_at:?} left the strip {offset} points from the notebook view"
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Pan {
    from: f32,
    to: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StripRest {
    NotesSidebar,
    NotebookView,
    InfoSidebar,
}

impl StripRest {
    fn at(strip_offset: f32) -> Self {
        if strip_offset > 1.0 {
            Self::NotesSidebar
        } else if strip_offset < -1.0 {
            Self::InfoSidebar
        } else {
            Self::NotebookView
        }
    }
}

fn pan(
    drawing: &mut PanDrawing<'_>,
    host: &mut TestHost<NotebookApp>,
    Pan { from, to }: Pan,
) -> Result<(), String> {
    let step = (to - from) / f32::from(MOVES_OF_A_PAN);
    let mut touch = |phase, x: f32| {
        drawing.refresh(host, |host| {
            send_finger(host, phase, Point::new(x, PAN_HEIGHT));
        })
    };
    touch(PointerPhase::Down, from)?;
    for number in 1..=MOVES_OF_A_PAN {
        touch(PointerPhase::Move, f32::from(number).mul_add(step, from))?;
    }
    touch(PointerPhase::Up, to)?;
    drawing.draw_until_rest(host)
}
