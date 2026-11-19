use std::time::Duration;

use geometry::{pixels_from_f64, pixels_from_whole, whole_pixels_toward_zero};
use host_contract::{HostRequest, HostTime, ScrollDelta, ScrollEvent, ScrollPhase, Scrolling};
use notebook_view::NotebookView;

/// How many text lines one line of a wheel that clicks moves the viewport.
pub const SCROLL_LINE_IN_TEXT_LINES: u16 = 3;

/// How much of its speed the momentum keeps from one millisecond to the next.
pub const MOMENTUM_KEPT_PER_MILLISECOND: f64 = 0.998;

/// The speed, in pixels a second, below which the momentum stops, and below which lifting the fingers starts none.
pub const MOMENTUM_STOP_SPEED: f64 = 20.0;

/// How long the fingers may rest on the trackpad before they lift and still start the momentum.
pub const FINGERS_STILL_BEFORE_LIFT: Duration = Duration::from_millis(50);

/// The longest wait for the momentum's next whole pixel that is drawn at the next screen refresh. A longer one is
/// waited for with a wake, so that no frame is drawn in which nothing moved.
pub const MOMENTUM_REFRESH_INTERVAL: Duration = Duration::from_micros(16_667);

const SPEED_KEPT_FROM_EARLIER_MOVES: f64 = 0.4;

/// What scrolling input means for a notebook view: how far each scroll moves its viewport, and the momentum after a
/// trackpad gesture when the host leaves the momentum to the app.
///
/// A line from a wheel that clicks is [`SCROLL_LINE_IN_TEXT_LINES`] text lines. The viewport moves in whole pixels,
/// and the fraction of a pixel left over is carried to the next scroll.
///
/// With [`Scrolling::AppMomentum`], lifting the fingers from the trackpad at a speed above [`MOMENTUM_STOP_SPEED`]
/// starts the momentum. Its speed is the speed of the fingers as they lifted, and it keeps
/// [`MOMENTUM_KEPT_PER_MILLISECOND`] of its speed each millisecond until it is slower than [`MOMENTUM_STOP_SPEED`].
/// It moves the viewport at each frame, by how far it has travelled at the frame's time, and stops at either end of
/// the notebook view, at new fingers on the trackpad and at a wheel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewportScrolling {
    makes_momentum: bool,
    line_height: u16,
    pixels_carried: f32,
    fingers: Option<FingerTrack>,
    momentum: Option<Momentum>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FingerTrack {
    last_move: HostTime,
    speed: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Momentum {
    start: HostTime,
    start_speed: f64,
    whole_pixels_moved: i32,
}

impl ViewportScrolling {
    /// Scrolling for a host whose scrolling ability is `scrolling`, in a text layout environment whose lines are
    /// `line_height` pixels tall.
    #[must_use]
    pub fn new(scrolling: Scrolling, line_height: u16) -> Self {
        Self {
            makes_momentum: scrolling == Scrolling::AppMomentum,
            line_height,
            ..Self::default()
        }
    }

    /// Moves the viewport of `view` by the scroll's delta, and stops at either end, for a scroll at `time`. Returns
    /// whether a frame is wanted: the viewport offset changed, or the momentum started.
    pub fn scroll(&mut self, view: &mut NotebookView, scroll: ScrollEvent, time: HostTime) -> bool {
        let pixels = match scroll.delta {
            ScrollDelta::Lines(lines) => {
                lines.y * f32::from(self.line_height) * f32::from(SCROLL_LINE_IN_TEXT_LINES)
            }
            ScrollDelta::Pixels(pixels) => pixels.y,
        };
        match scroll.phase {
            ScrollPhase::Wheel => self.momentum = None,
            ScrollPhase::FingerStart => {
                self.momentum = None;
                self.fingers = Some(FingerTrack {
                    last_move: time,
                    speed: None,
                });
            }
            ScrollPhase::FingerMove => self.track_fingers(pixels, time),
            ScrollPhase::FingerEnd
            | ScrollPhase::MomentumStart
            | ScrollPhase::MomentumMove
            | ScrollPhase::MomentumEnd => {}
        }
        let moved = self.move_viewport(view, pixels);
        let momentum_started =
            scroll.phase == ScrollPhase::FingerEnd && self.lift_fingers(view, time);
        moved || momentum_started
    }

    /// Whether the momentum is moving the viewport, so that the next frame should follow it.
    #[must_use]
    pub const fn has_momentum(&self) -> bool {
        self.momentum.is_some()
    }

    /// Moves the viewport of `view` as far as the momentum has travelled at `time`, the time of the frame being
    /// drawn, and says what to ask the host for to draw its next whole pixel: a frame, a wake at the time it moves,
    /// or nothing once it has stopped.
    pub fn follow_momentum(
        &mut self,
        view: &mut NotebookView,
        time: HostTime,
    ) -> Option<HostRequest> {
        let mut momentum = self.momentum.take()?;
        let since_start = time.0.saturating_sub(momentum.start.0);
        let whole_pixels = momentum.whole_pixels_at(since_start);
        let asked = whole_pixels - momentum.whole_pixels_moved;
        let viewport_offset_before = view.viewport_offset();
        view.scroll_by(i64::from(asked));
        let moved = view.viewport_offset().abs_diff(viewport_offset_before);
        if moved != u64::from(asked.unsigned_abs()) {
            return None;
        }
        momentum.whole_pixels_moved = whole_pixels;
        let next_pixel_after = momentum.next_whole_pixel_after()?;
        self.momentum = Some(momentum);
        let next_pixel_time = HostTime(momentum.start.0 + next_pixel_after);
        if next_pixel_after.saturating_sub(since_start) <= MOMENTUM_REFRESH_INTERVAL {
            Some(HostRequest::Frame)
        } else {
            Some(HostRequest::WakeAt(next_pixel_time))
        }
    }

    fn track_fingers(&mut self, pixels: f32, time: HostTime) {
        let Some(fingers) = self.fingers.as_mut() else {
            self.fingers = Some(FingerTrack {
                last_move: time,
                speed: None,
            });
            return;
        };
        let since_last_move = time.0.saturating_sub(fingers.last_move.0).as_secs_f64();
        if since_last_move <= 0.0 {
            return;
        }
        let move_speed = f64::from(pixels) / since_last_move;
        fingers.speed = Some(fingers.speed.map_or(move_speed, |speed| {
            speed.mul_add(
                SPEED_KEPT_FROM_EARLIER_MOVES,
                move_speed * (1.0 - SPEED_KEPT_FROM_EARLIER_MOVES),
            )
        }));
        fingers.last_move = time;
    }

    fn lift_fingers(&mut self, view: &NotebookView, time: HostTime) -> bool {
        let Some(fingers) = self.fingers.take() else {
            return false;
        };
        let still = time.0.saturating_sub(fingers.last_move.0);
        if !self.makes_momentum || still > FINGERS_STILL_BEFORE_LIFT {
            return false;
        }
        let Some(speed) = fingers
            .speed
            .filter(|speed| speed.abs() > MOMENTUM_STOP_SPEED)
            .filter(|speed| !is_at_end_toward(view, *speed))
        else {
            return false;
        };
        self.pixels_carried = 0.0;
        self.momentum = Some(Momentum {
            start: time,
            start_speed: speed,
            whole_pixels_moved: 0,
        });
        true
    }

    fn move_viewport(&mut self, view: &mut NotebookView, pixels: f32) -> bool {
        self.pixels_carried += pixels;
        let whole_pixels = whole_pixels_toward_zero(self.pixels_carried);
        self.pixels_carried -= pixels_from_whole(whole_pixels);
        let viewport_offset_before = view.viewport_offset();
        view.scroll_by(i64::from(whole_pixels));
        view.viewport_offset() != viewport_offset_before
    }
}

fn is_at_end_toward(view: &NotebookView, speed: f64) -> bool {
    if speed < 0.0 {
        view.viewport_offset() == 0
    } else {
        view.viewport_bottom() >= view.notebook_height()
    }
}

impl Momentum {
    fn slowing_per_second() -> f64 {
        -MOMENTUM_KEPT_PER_MILLISECOND.ln() * 1000.0
    }

    fn duration(self) -> Duration {
        Duration::from_secs_f64(
            (self.start_speed.abs() / MOMENTUM_STOP_SPEED).ln() / Self::slowing_per_second(),
        )
    }

    fn distance_at(self, since_start: Duration) -> f64 {
        let seconds = since_start.min(self.duration()).as_secs_f64();
        let slowing = Self::slowing_per_second();
        self.start_speed / slowing * (1.0 - (-slowing * seconds).exp())
    }

    fn whole_pixels_at(self, since_start: Duration) -> i32 {
        whole_pixels_toward_zero(pixels_from_f64(self.distance_at(since_start)))
    }

    fn next_whole_pixel_after(self) -> Option<Duration> {
        let duration = self.duration();
        if self.whole_pixels_at(duration) == self.whole_pixels_moved {
            return None;
        }
        let next_distance = f64::from(self.whole_pixels_moved.unsigned_abs() + 1);
        let slowing = Self::slowing_per_second();
        let left = 1.0 - next_distance * slowing / self.start_speed.abs();
        let seconds = -left.ln() / slowing;
        Some(Duration::from_secs_f64(seconds).min(duration))
    }
}
