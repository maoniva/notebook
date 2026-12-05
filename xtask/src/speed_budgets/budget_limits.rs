/// A limit a budget holds a measurement to, which decides whether the measurement is within it.
pub trait BudgetLimit {
    /// What a measurement gives the limit to decide on.
    type Measured;
    /// Whether the measurement is within the limit.
    fn holds(&self, measured: Self::Measured) -> bool;
    /// The limit, as a report writes it.
    fn words(&self) -> String;
}

/// At most so many milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Milliseconds(pub f64);

impl BudgetLimit for Milliseconds {
    type Measured = f64;
    fn holds(&self, measured: f64) -> bool {
        measured <= self.0
    }
    fn words(&self) -> String {
        format!("{} ms", self.0)
    }
}

/// At most so many pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pixels(pub u32);

impl BudgetLimit for Pixels {
    type Measured = f64;
    fn holds(&self, measured: f64) -> bool {
        measured <= f64::from(self.0)
    }
    fn words(&self) -> String {
        format!("{} pixels", self.0)
    }
}

/// At most so many frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frames(pub usize);

impl BudgetLimit for Frames {
    type Measured = usize;
    fn holds(&self, measured: usize) -> bool {
        measured <= self.0
    }
    fn words(&self) -> String {
        format!("{} frames", self.0)
    }
}

/// At least `count` in `out_of` within `milliseconds`. It is given the time at that rank, or none when nothing was
/// measured or a measurement does not count. A script reads it as `<count>/<out of>/<milliseconds>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShareWithin {
    /// How many.
    pub count: f64,
    /// Out of how many.
    pub out_of: f64,
    /// The time they are within.
    pub milliseconds: f64,
}

impl ShareWithin {
    /// The share as a fraction.
    pub fn fraction(&self) -> f64 {
        self.count / self.out_of
    }
}

impl BudgetLimit for ShareWithin {
    type Measured = Option<f64>;
    fn holds(&self, measured: Option<f64>) -> bool {
        measured.is_some_and(|at_rank| at_rank <= self.milliseconds)
    }
    fn words(&self) -> String {
        format!(
            "{} in {} within {} ms",
            self.count, self.out_of, self.milliseconds
        )
    }
}

impl std::fmt::Display for ShareWithin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}/{}", self.count, self.out_of, self.milliseconds)
    }
}

/// At most `count` in `out_of`. It is given the share, as a fraction, and a script reads it as `<count>/<out of>`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShareAtMost {
    /// How many.
    pub count: f64,
    /// Out of how many.
    pub out_of: f64,
}

impl std::fmt::Display for ShareAtMost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.count, self.out_of)
    }
}

/// At most `count` frames in `out_of` over `milliseconds`. It is given the share of frames over, as a fraction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlowFrameShare {
    /// How many.
    pub count: f64,
    /// Out of how many.
    pub out_of: f64,
    /// The time a slow frame is over.
    pub milliseconds: f64,
}

impl BudgetLimit for SlowFrameShare {
    type Measured = f64;
    fn holds(&self, measured: f64) -> bool {
        measured <= self.count / self.out_of
    }
    fn words(&self) -> String {
        format!("{} in {}", self.count, self.out_of)
    }
}
