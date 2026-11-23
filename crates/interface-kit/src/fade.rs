use geometry::whole_pixels_nearest;
use host_contract::HostTime;

use crate::Easing;

/// How a control fades: how long a whole fade in and a whole fade out take, in milliseconds, and how a fade out eases.
/// A fade in of 0 shows the control whole at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FadeTimes {
    /// How long a whole fade in takes, from not drawn to drawn whole.
    pub in_millis: u16,
    /// How long a whole fade out takes, from drawn whole to not drawn.
    pub out_millis: u16,
    /// How a fade out moves over its time.
    pub out_easing: Easing,
}

/// A control fading in and out, at the times it is given, by how opaque it is: from 0 for not drawn to 255 for drawn
/// whole.
///
/// It starts hidden. Each change of whether it is shown starts from how opaque it is then, so a fade turned back
/// halfway goes back from halfway, taking the part of a whole fade's time that its distance is of the whole.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fade {
    shown: bool,
    opacity_at_change: u8,
    changed_at: HostTime,
}

impl Fade {
    /// Starts fading in at `time` when `shown`, and out when not, and says whether that changed anything.
    pub fn show(&mut self, shown: bool, time: HostTime, times: FadeTimes) -> bool {
        if self.shown == shown {
            return false;
        }
        self.opacity_at_change = self.opacity(time, times);
        self.shown = shown;
        self.changed_at = time;
        true
    }

    /// Whether it is shown or fading in, rather than fading out or hidden.
    #[must_use]
    pub const fn is_shown(&self) -> bool {
        self.shown
    }

    /// How opaque it is at `time`, from 0 to 255.
    #[must_use]
    pub fn opacity(&self, time: HostTime, times: FadeTimes) -> u8 {
        let (goal, whole_millis, easing) = if self.shown {
            (255.0, times.in_millis, Easing::Linear)
        } else {
            (0.0, times.out_millis, times.out_easing)
        };
        let start = f64::from(self.opacity_at_change);
        let distance = goal - start;
        let millis = f64::from(whole_millis) * distance.abs() / 255.0;
        let elapsed = time.0.saturating_sub(self.changed_at.0).as_secs_f64() * 1000.0;
        let progress = if millis > 0.0 {
            (elapsed / millis).min(1.0)
        } else {
            1.0
        };
        let opacity = whole_pixels_nearest(easing.at(progress).mul_add(distance, start));
        u8::try_from(opacity.clamp(0, 255)).unwrap_or(u8::MAX)
    }

    /// Whether it has stopped changing by `time`: drawn whole while shown, or not drawn while hidden.
    #[must_use]
    pub fn is_still(&self, time: HostTime, times: FadeTimes) -> bool {
        let opacity = self.opacity(time, times);
        if self.shown {
            opacity == 255
        } else {
            opacity == 0
        }
    }
}
