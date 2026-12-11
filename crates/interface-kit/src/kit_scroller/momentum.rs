use std::time::Duration;

use host_contract::HostTime;

/// How much of its speed the momentum keeps from one millisecond to the next.
pub const MOMENTUM_KEPT_PER_MILLISECOND: f64 = 0.998;

/// The speed, in pixels a second, below which the momentum stops, and below which letting go starts none.
pub const MOMENTUM_STOP_SPEED: f64 = 20.0;

/// How long the fingers may rest before they lift and still start the momentum.
pub const FINGERS_STILL_BEFORE_LIFT: Duration = Duration::from_millis(50);

/// The longest wait for the momentum's next whole pixel that is drawn at the next screen refresh. A longer one is
/// waited for with a wake.
pub const MOMENTUM_REFRESH_INTERVAL: Duration = Duration::from_micros(16_667);

const SPEED_KEPT_FROM_EARLIER_MOVES: f64 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeedTrack {
    last_move: HostTime,
    speed: Option<f64>,
}

impl SpeedTrack {
    pub const fn starting_at(time: HostTime) -> Self {
        Self {
            last_move: time,
            speed: None,
        }
    }

    pub fn follow(&mut self, distance: f64, time: HostTime) {
        let since_last_move = time.0.saturating_sub(self.last_move.0).as_secs_f64();
        if since_last_move <= 0.0 {
            return;
        }
        let move_speed = distance / since_last_move;
        self.speed = Some(self.speed.map_or(move_speed, |speed| {
            speed.mul_add(
                SPEED_KEPT_FROM_EARLIER_MOVES,
                move_speed * (1.0 - SPEED_KEPT_FROM_EARLIER_MOVES),
            )
        }));
        self.last_move = time;
    }

    pub fn speed_at_lift(self, time: HostTime) -> Option<f64> {
        let still = time.0.saturating_sub(self.last_move.0);
        self.speed
            .filter(|_| still <= FINGERS_STILL_BEFORE_LIFT)
            .filter(|speed| speed.abs() > MOMENTUM_STOP_SPEED)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Momentum {
    start: HostTime,
    start_offset: f64,
    start_speed: f64,
}

impl Momentum {
    pub const fn new(start: HostTime, start_offset: f64, start_speed: f64) -> Self {
        Self {
            start,
            start_offset,
            start_speed,
        }
    }

    pub fn carry_by(&mut self, distance: f64) {
        self.start_offset += distance;
    }

    pub fn offset_at(self, time: HostTime) -> f64 {
        self.start_offset + self.whole_pixels_at(time.0.saturating_sub(self.start.0))
    }

    pub fn next_whole_pixel_after(self, time: HostTime) -> Option<HostTime> {
        let duration = self.duration();
        let moved = self
            .whole_pixels_at(time.0.saturating_sub(self.start.0))
            .abs();
        if self.whole_pixels_at(duration).abs() <= moved {
            return None;
        }
        let slowing = slowing_per_second();
        let left = 1.0 - (moved + 1.0) * slowing / self.start_speed.abs();
        let seconds = -left.ln() / slowing;
        Some(HostTime(
            self.start.0 + Duration::from_secs_f64(seconds).min(duration),
        ))
    }

    pub const fn moves_forward(self) -> bool {
        self.start_speed > 0.0
    }

    fn whole_pixels_at(self, since_start: Duration) -> f64 {
        let seconds = since_start.min(self.duration()).as_secs_f64();
        let slowing = slowing_per_second();
        let distance = self.start_speed / slowing * (1.0 - (-slowing * seconds).exp());
        f64::from(geometry::pixels_from_f64(distance).trunc())
    }

    fn duration(self) -> Duration {
        Duration::from_secs_f64(
            (self.start_speed.abs() / MOMENTUM_STOP_SPEED).ln() / slowing_per_second(),
        )
    }
}

/// How far momentum that sets off at `speed`, in pixels a second, carries before it would come to rest, in pixels,
/// were it to slow for ever.
pub fn momentum_distance(speed: f64) -> f64 {
    speed / slowing_per_second()
}

fn slowing_per_second() -> f64 {
    -MOMENTUM_KEPT_PER_MILLISECOND.ln() * 1000.0
}
