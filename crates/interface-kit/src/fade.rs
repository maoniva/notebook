use host_contract::HostTime;

use crate::Theme;

/// A control fading in and out, at the speeds its theme gives, by how opaque it is: from 0 for not drawn to 255 for
/// drawn whole.
///
/// It starts hidden. Each change of whether it is shown starts from how opaque it is then, so a fade turned back
/// halfway goes back from halfway.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fade {
    shown: bool,
    opacity_at_change: u8,
    changed_at: HostTime,
}

impl Fade {
    /// Whether it is shown or fading in, as opposed to hidden or fading out.
    #[must_use]
    pub const fn is_shown(&self) -> bool {
        self.shown
    }

    /// Starts fading in at `time` when `shown`, and out when not, and says whether that changed anything.
    pub fn show(&mut self, shown: bool, time: HostTime, theme: &Theme) -> bool {
        if self.shown == shown {
            return false;
        }
        self.opacity_at_change = self.opacity(time, theme);
        self.shown = shown;
        self.changed_at = time;
        true
    }

    /// How opaque it is at `time`, from 0 to 255.
    #[must_use]
    pub fn opacity(&self, time: HostTime, theme: &Theme) -> u8 {
        let goal: u32 = if self.shown { 255 } else { 0 };
        let start = u32::from(self.opacity_at_change);
        let whole_fade = u128::from(if self.shown {
            theme.fade_in_millis
        } else {
            theme.fade_out_millis
        });
        let elapsed = time.0.saturating_sub(self.changed_at.0).as_millis();
        let distance = u128::from(goal.abs_diff(start));
        let moved = (elapsed * 255)
            .checked_div(whole_fade)
            .map_or(distance, |moved| moved.min(distance));
        let moved = u32::try_from(moved).unwrap_or(u32::MAX);
        let opacity = if self.shown {
            start + moved
        } else {
            start.saturating_sub(moved)
        };
        u8::try_from(opacity).unwrap_or(u8::MAX)
    }

    /// Whether it has stopped changing by `time`: drawn whole while shown, or not drawn while hidden.
    #[must_use]
    pub fn is_still(&self, time: HostTime, theme: &Theme) -> bool {
        let opacity = self.opacity(time, theme);
        if self.shown {
            opacity == 255
        } else {
            opacity == 0
        }
    }
}
