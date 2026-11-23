/// How an animation moves over its time: from the share of its time gone, 0 to 1, the share of its distance moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Easing {
    /// At one speed throughout.
    Linear,
    /// Fast at first and slowing to a stop, as a cubic: 1 - (1 - t)³.
    CubicOut,
}

impl Easing {
    /// The share of its distance moved once `progress` of its time has gone, both from 0 to 1.
    #[must_use]
    pub fn at(self, progress: f64) -> f64 {
        let progress = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => progress,
            Self::CubicOut => 1.0 - (1.0 - progress).powi(3),
        }
    }
}
