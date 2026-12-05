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
#[cfg(target_os = "ios")]
mod plan;
#[cfg(target_os = "ios")]
mod posting;
mod records;
mod summary;

use std::rc::Rc;
use std::time::Instant;

pub use frame_records::{FrameRecords, PostFacts, PostScope};
pub use records::SectionKind;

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
    /// When the program started, for the time to its first frame presented.
    pub program_started: Instant,
}

/// Watches the frames the host draws on this thread from now on, and gives the scene watcher that lays the measuring
/// screen over the app when its scene shows, for [`host_ios::IosOptions`].
#[must_use]
pub fn measuring_scene_watcher(options: MeasuringOptions) -> Box<dyn host_ios::SceneWatcher> {
    let records = Rc::new(FrameRecords::new(
        options.program_started,
        Box::new(Instant::now),
    ));
    let watcher: Rc<dyn host_ios::FrameWatcher> = Rc::<FrameRecords>::clone(&records);
    host_ios::watch_frames(watcher);
    controller_scene_watcher(options, records)
}

#[cfg(target_os = "ios")]
fn controller_scene_watcher(
    options: MeasuringOptions,
    records: Rc<FrameRecords>,
) -> Box<dyn host_ios::SceneWatcher> {
    Box::new(controller::MeasuringScene::new(options, records))
}

#[cfg(not(target_os = "ios"))]
fn controller_scene_watcher(
    options: MeasuringOptions,
    records: Rc<FrameRecords>,
) -> Box<dyn host_ios::SceneWatcher> {
    drop((options, records));
    Box::new(NoScene)
}

#[cfg(not(target_os = "ios"))]
struct NoScene;

#[cfg(not(target_os = "ios"))]
impl host_ios::SceneWatcher for NoScene {}
