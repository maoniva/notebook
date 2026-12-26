mod turning_shape;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use drawing::{DisplayList, FrameSize, KeptImageCounts};
use geometry::{Insets, Point, Scale, Size, whole_pixels_covering, whole_pixels_u16};
use host_contract::{App, Frame, HostState, PointerPhase};
use host_shared::FrameLog;
use host_test::{TestHost, ios_state};
use interface_kit::LayersOff;
use notebook_app::NotebookApp;
use notebook_model::Time;
use notebook_store_sqlite::start_storage_thread;

use crate::generated_library::refuse_protected_data_folder;
use crate::timing_host::{FRAME_INTERVAL, send_finger};
use turning_shape::{
    FRAMES_OF_A_TURN, TurningShapeHost, drawn_over, turn_once_more, turning_shape_app,
};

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

/// The line a scenario writes to its frame log just before the frames it measures.
pub const LAYER_SCENARIO_STARTED: &str = "scenario started";
/// The line a scenario writes to its frame log just after the frames it measures.
pub const LAYER_SCENARIO_STOPPED: &str = "scenario stopped";

/// A scenario of frame layers the test host runs as an iPhone, since the Linux program passes no touches
/// (`docs/design/frame-layers.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerScenario {
    /// A finger pans the strip to the notes sidebar and back, and to the info sidebar and back.
    StripPan,
    /// A small shape turns over the notebook view, which stands still.
    Spinner,
}

impl LayerScenario {
    /// Every scenario by its name on the command line.
    pub const NAMES: &[(&str, Self)] = &[("strip-pan", Self::StripPan), ("spinner", Self::Spinner)];
}

/// What draws a scenario's frames, and keeps what it keeps of their layers from one to the next.
pub trait LayerScenarioRenderer {
    /// Draws one frame of `size` device pixels, given as the stretches of its display list between its platform view
    /// slots, and waits until it is drawn.
    ///
    /// # Errors
    ///
    /// Returns what failed.
    fn draw(
        &mut self,
        stretches: &[DisplayList],
        scale: Scale,
        size: FrameSize,
    ) -> Result<(), String>;

    /// What the last frame did with the images kept of its layers, or none while frames are drawn straight through.
    fn kept_image_counts(&self) -> Option<KeptImageCounts>;
}

/// One run of a scenario: what it draws and how often.
#[derive(Clone, Debug)]
pub struct LayerScenarioRun {
    /// The scenario.
    pub scenario: LayerScenario,
    /// The library file the app opens.
    pub library_file: PathBuf,
    /// The kinds of layer that are off.
    pub layers_off: LayersOff,
    /// How many passes over the scenario are measured, after one that is not. A pass is four pans, or one whole turn of
    /// the shape.
    pub passes: u16,
}

/// Runs a scenario on the test host as an iPhone of 393 by 852 points at a scale of 3, and draws each frame through `renderer`.
///
/// It writes each frame to `frame_log` as a host does: the app's part and the drawing, and what the frame did with the
/// kept images. The frames measured lie between the lines [`LAYER_SCENARIO_STARTED`] and [`LAYER_SCENARIO_STOPPED`];
/// those before them open the app and run the scenario once, so that the graphics card has compiled what it needs.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, storage fails, a frame is not drawn, the app never
/// comes to rest, or a pan did not take the strip to the sidebar.
pub fn run_layer_scenario(
    run: &LayerScenarioRun,
    renderer: &mut dyn LayerScenarioRenderer,
    frame_log: &mut FrameLog,
) -> Result<(), String> {
    refuse_protected_data_folder(&run.library_file)?;
    let mut drawing = ScenarioDrawing {
        renderer,
        frame_log,
    };
    let mut host = open_on_an_iphone(&run.library_file, run.layers_off)?;
    drawing.draw_until_rest(&mut host)?;
    match run.scenario {
        LayerScenario::StripPan => drawing.in_passes(run.passes, |drawing| {
            pan_to_each_sidebar_and_back(drawing, &mut host)
        }),
        LayerScenario::Spinner => {
            let still = host.force_frame().clone();
            let mut shape = turning_shape_app(host_state(), run.layers_off);
            drawing.in_passes(run.passes, |drawing| {
                turn_once_over(drawing, &still, &mut shape)
            })
        }
    }
}

fn host_state() -> HostState {
    let mut state = ios_state(IPHONE_SCREEN);
    state.area.scale = IPHONE_SCALE;
    state.area.covered = IPHONE_COVERED;
    state
}

fn open_on_an_iphone(
    library_file: &Path,
    layers_off: LayersOff,
) -> Result<TestHost<NotebookApp>, String> {
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let app = NotebookApp::new(storage, library_file.to_owned(), LAUNCHED_AT, NEW_IDS_SEED)
        .with_layers_off(layers_off);
    Ok(TestHost::new(app, host_state()))
}

struct ScenarioDrawing<'run> {
    renderer: &'run mut dyn LayerScenarioRenderer,
    frame_log: &'run mut FrameLog,
}

impl ScenarioDrawing<'_> {
    fn in_passes(
        &mut self,
        passes: u16,
        mut pass: impl FnMut(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        pass(self)?;
        self.frame_log.happening(LAYER_SCENARIO_STARTED, "");
        for _ in 0..passes {
            pass(self)?;
        }
        self.frame_log.happening(LAYER_SCENARIO_STOPPED, "");
        Ok(())
    }

    fn draw(&mut self, frame: &Frame, started: Instant) -> Result<(), String> {
        let app_done = Instant::now();
        let stretches = frame.display_list.split_at_slots().stretches;
        self.renderer
            .draw(&stretches, frame.scale, device_size(frame))?;
        self.frame_log.frame_presented(started, app_done);
        if let Some(counts) = self.renderer.kept_image_counts() {
            self.frame_log.frame_kept_images(counts);
        }
        Ok(())
    }

    fn refresh<A: App>(
        &mut self,
        host: &mut TestHost<A>,
        input: impl FnOnce(&mut TestHost<A>),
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
    drawing: &mut ScenarioDrawing<'_>,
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
    drawing: &mut ScenarioDrawing<'_>,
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

fn turn_once_over(
    drawing: &mut ScenarioDrawing<'_>,
    still: &Frame,
    shape: &mut TurningShapeHost,
) -> Result<(), String> {
    turn_once_more(shape);
    for _ in 0..FRAMES_OF_A_TURN {
        shape.advance_time(FRAME_INTERVAL);
        let started = Instant::now();
        let turned = shape.refresh().ok_or("the shape stopped turning")?;
        let frame = Frame {
            display_list: drawn_over(&still.display_list, &turned.display_list)?,
            ..still.clone()
        };
        drawing.draw(&frame, started)?;
    }
    Ok(())
}
