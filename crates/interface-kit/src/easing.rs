/// How an animation moves over its time: from the share of its time gone, 0 to 1, the share of its distance moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Easing {
    /// At one speed throughout.
    Linear,
    /// Fast at first and slowing to a stop, as a cubic: 1 - (1 - t)³.
    CubicOut,
    /// Slow at first, fast in the middle and slowing to a stop, as a cubic each half: 4t³ up to halfway, and
    /// 1 - (2 - 2t)³ / 2 after.
    CubicInOut,
}

impl Easing {
    /// The share of its distance moved once `progress` of its time has gone, both from 0 to 1.
    #[must_use]
    pub fn at(self, progress: f64) -> f64 {
        let progress = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => progress,
            Self::CubicOut => 1.0 - (1.0 - progress).powi(3),
            Self::CubicInOut if progress < 0.5 => 4.0 * progress.powi(3),
            Self::CubicInOut => 1.0 - 2.0f64.mul_add(-progress, 2.0).powi(3) / 2.0,
        }
    }

    /// How fast its share of distance grows once `progress` of its time has gone: the slope of [`Easing::at`].
    #[must_use]
    pub fn slope_at(self, progress: f64) -> f64 {
        let progress = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => 1.0,
            Self::CubicOut => 3.0 * (1.0 - progress).powi(2),
            Self::CubicInOut if progress < 0.5 => 12.0 * progress.powi(2),
            Self::CubicInOut => 3.0 * 2.0f64.mul_add(-progress, 2.0).powi(2),
        }
    }
}
