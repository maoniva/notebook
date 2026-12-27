use std::io::Write;
use std::time::{Duration, Instant};

use geometry::{Point, Size};
use host_contract::{Modifiers, PointerButton, PointerEvent, PointerId, PointerKind, PointerPhase};
use host_test::{TestHost, linux_desktop_state};
use host_test_apps::{ControlsApp, ControlsPage};

use crate::timing_host::FRAME_INTERVAL;

const ROUNDS: u32 = 40;
const MOST_FRAMES_OF_A_MOVE: u32 = 200;
const APP_AREA: Size = Size::new(400.0, 360.0);
const SPRING_BUTTON: Point = Point::new(124.0, 34.0);

/// Times the frames of one animation running, on the kit's animation page of the test app in a 400 by 360 app area
/// of the test host, as `measure-animation` does.
///
/// Each of 40 rounds presses "Spring", which moves the page's box to its other end on the theme's spring, and writes
/// `animation frame: ms=..` for each frame until the box rests: the press and the first frame after it, then each
/// frame, the app's part.
///
/// # Errors
///
/// Returns why when the box never comes to rest.
pub fn time_animation(out: &mut dyn Write) -> Result<(), String> {
    let mut host = TestHost::new(
        ControlsApp::new(ControlsPage::Animation),
        linux_desktop_state(APP_AREA),
    );
    host.refresh();
    for round in 1..=ROUNDS {
        let mut started = Instant::now();
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            host.send_pointer(PointerEvent {
                pointer: PointerId(0),
                kind: PointerKind::Mouse,
                phase,
                position: SPRING_BUTTON,
                button: Some(PointerButton::Primary),
                modifiers: Modifiers::NONE,
                told_late_by: Duration::ZERO,
            });
        }
        let mut rested = false;
        for _ in 0..MOST_FRAMES_OF_A_MOVE {
            host.advance_time(FRAME_INTERVAL);
            if host.refresh().is_none() {
                rested = true;
                break;
            }
            let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
            writeln!(out, "animation frame: ms={milliseconds:.3}")
                .map_err(|error| error.to_string())?;
            started = Instant::now();
        }
        if !rested {
            return Err(format!("the box of round {round} never came to rest"));
        }
    }
    Ok(())
}
