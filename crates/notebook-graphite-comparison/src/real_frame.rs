use std::path::Path;
use std::time::Duration;

use drawing::{DisplayList, FrameSize};
use geometry::{Scale, Size, whole_pixels_covering, whole_pixels_u16};
use host_contract::HostState;
use host_test::{TestHost, ios_state, linux_desktop_state};
use notebook_app::NotebookApp;
use notebook_model::Time;
use notebook_store_sqlite::start_storage_thread;

const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const MOST_FRAMES_TO_SETTLE: u32 = 2000;
const RANDOM_SEED: u64 = 305;
const FIXED_LAUNCH_TIME: Time = Time::from_unix_millis(1_796_472_000_000);

/// A view the comparison draws the app in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComparedView {
    /// A desktop window of 1200 by 900 at a scale of 1.
    DesktopWindow,
    /// An iPhone's screen of 393 by 852 points at a scale of 3.
    IphoneScreen,
}

impl ComparedView {
    pub const ALL: [Self; 2] = [Self::DesktopWindow, Self::IphoneScreen];

    pub const fn name(self) -> &'static str {
        match self {
            Self::DesktopWindow => "desktop-window",
            Self::IphoneScreen => "iphone-screen",
        }
    }

    const fn host_state(self) -> HostState {
        match self {
            Self::DesktopWindow => linux_desktop_state(Size::new(1200.0, 900.0)),
            Self::IphoneScreen => {
                let mut state = ios_state(Size::new(393.0, 852.0));
                state.area.scale = Scale(3.0);
                state
            }
        }
    }
}

/// The app's frame of one view, as the test host draws it once the library has opened and nothing moves.
pub struct RealFrame {
    pub display_list: DisplayList,
    pub scale: Scale,
    pub size: FrameSize,
}

/// Opens `library_file` in `view`, launched at one fixed time so that every run draws the same frame, and takes the
/// app's frame once the library has opened, its notebook view has a viewport anchor, and nothing moves.
///
/// # Errors
///
/// Returns what failed when storage could not start, or when the library did not open and settle within
/// `MOST_FRAMES_TO_SETTLE` frames, so that no frame of an unopened app is timed.
pub fn real_frame(library_file: &Path, view: ComparedView) -> Result<RealFrame, String> {
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let app = NotebookApp::new(
        storage,
        library_file.to_owned(),
        FIXED_LAUNCH_TIME,
        RANDOM_SEED,
    );
    let mut host = TestHost::new(app, view.host_state());
    if !settled_with_the_library_open(&mut host) {
        return Err(format!(
            "{} did not open and settle within {MOST_FRAMES_TO_SETTLE} frames",
            library_file.display()
        ));
    }
    let frame = host.force_frame();
    Ok(RealFrame {
        display_list: frame.display_list.clone(),
        scale: frame.scale,
        size: FrameSize {
            width: whole_pixels_u16(whole_pixels_covering(frame.size.width * frame.scale.0)),
            height: whole_pixels_u16(whole_pixels_covering(frame.size.height * frame.scale.0)),
        },
    })
}

fn settled_with_the_library_open(host: &mut TestHost<NotebookApp>) -> bool {
    (0..MOST_FRAMES_TO_SETTLE).any(|_| {
        std::thread::sleep(Duration::from_millis(1));
        host.answer_key_store_requests();
        host.pass_thread_wakes();
        host.advance_time(FRAME_INTERVAL);
        host.refresh().is_none() && host.app().viewport_anchor().is_some()
    })
}
