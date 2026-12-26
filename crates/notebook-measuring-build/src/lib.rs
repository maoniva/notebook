//! The measuring build of the iPhone app, a tool that is kept (`docs/installing.md`, "The measuring build").
//!
//! It lays a screen over the app with a pass that drives the app itself and one by hand, records each frame the host
//! draws through the host's frame watcher, and posts what it recorded to a listener. Only the program
//! `notebook-ios-measuring` uses it, so the app that ships neither compiles nor holds it (ADR 0016). Its seam is
//! [`FrameRecords`], the frame watcher and the posts it builds, which is built on every platform so that it is tested
//! on Linux; the screen and the passes are built for iOS alone.

#[cfg(target_os = "ios")]
mod controller;
#[cfg(target_os = "ios")]
mod device;
mod frame_records;
#[cfg(feature = "layer-switches")]
mod launch_layer_switches;
#[cfg(target_os = "ios")]
mod plan;
#[cfg(target_os = "ios")]
mod posting;
mod records;
mod summary;

use std::rc::Rc;
use std::time::Instant;

use host_contract::Frame;

pub use frame_records::{FrameRecords, PostFacts, PostScope};
#[cfg(feature = "layer-switches")]
pub use launch_layer_switches::LaunchLayerSwitches;
pub use records::SectionKind;

/// Gives the frames of a small shape turning over the frame it is handed, one at each call, or why there is none.
pub type TurningShape = Box<dyn FnMut(&Frame) -> Result<Frame, String>>;

/// What the measuring build is told when the program starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasuringOptions {
    /// The listener's address, as `host:port`.
    pub listener: String,
    /// What names the build: its branch and commit.
    pub build: String,
    /// Starts the pass that drives itself as soon as the scene shows, with no touch, for a run in the simulator.
    pub starts_itself: bool,
    /// The arrangement for a first use the program was started with, by its name, for the posts to say.
    pub first_use: String,
    /// The switches of frame layers the program was started with, for the posts to say; none in a build that takes none.
    pub layer_switches: String,
    /// When the program started, for the time to its first frame presented.
    pub program_started: Instant,
}

/// Watches the frames the host draws on this thread from now on, and gives the scene watcher that lays the measuring
/// screen over the app when its scene shows, for [`host_ios::IosOptions`].
#[must_use]
pub fn measuring_scene_watcher(options: MeasuringOptions) -> Box<dyn host_ios::SceneWatcher> {
    scene_watcher(options, None)
}

/// As [`measuring_scene_watcher`], with the scenarios of frame layers as the pass that drives itself.
///
/// The spinner over a still screen is `turning_shape`, since the app shows none (`docs/design/frame-layers.md`).
#[must_use]
pub fn layer_scenarios_scene_watcher(
    options: MeasuringOptions,
    turning_shape: TurningShape,
) -> Box<dyn host_ios::SceneWatcher> {
    scene_watcher(options, Some(turning_shape))
}

fn scene_watcher(
    options: MeasuringOptions,
    turning_shape: Option<TurningShape>,
) -> Box<dyn host_ios::SceneWatcher> {
    let records = Rc::new(FrameRecords::new(
        options.program_started,
        Box::new(Instant::now),
    ));
    let watcher: Rc<dyn host_ios::FrameWatcher> = Rc::<FrameRecords>::clone(&records);
    host_ios::watch_frames(watcher);
    controller_scene_watcher(options, turning_shape, records)
}

#[cfg(target_os = "ios")]
fn controller_scene_watcher(
    options: MeasuringOptions,
    turning_shape: Option<TurningShape>,
    records: Rc<FrameRecords>,
) -> Box<dyn host_ios::SceneWatcher> {
    Box::new(controller::MeasuringScene::new(
        options,
        turning_shape,
        records,
    ))
}

#[cfg(not(target_os = "ios"))]
fn controller_scene_watcher(
    options: MeasuringOptions,
    turning_shape: Option<TurningShape>,
    records: Rc<FrameRecords>,
) -> Box<dyn host_ios::SceneWatcher> {
    drop((options, turning_shape, records));
    Box::new(NoScene)
}

#[cfg(not(target_os = "ios"))]
struct NoScene;

#[cfg(not(target_os = "ios"))]
impl host_ios::SceneWatcher for NoScene {}
