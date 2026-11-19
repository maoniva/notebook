/// The values sorted from smallest to largest, for reading off their median and other ranks.
pub struct Sorted(Vec<f64>);

impl Sorted {
    /// Sorts the values.
    pub fn new(mut values: Vec<f64>) -> Self {
        values.sort_by(f64::total_cmp);
        Self(values)
    }

    /// How many values there are.
    pub const fn count(&self) -> usize {
        self.0.len()
    }

    /// The middle value, or the mean of the two middle values. Zero when there are none.
    pub fn median(&self) -> f64 {
        let middle = self.0.len() / 2;
        match self.0.len() {
            0 => 0.0,
            length if length % 2 == 1 => self.0[middle],
            _ => f64::midpoint(self.0[middle - 1], self.0[middle]),
        }
    }

    /// The smallest value that `fraction` of the values are at or below: the nearest rank. Zero when there are
    /// none.
    pub fn at_rank(&self, fraction: f64) -> f64 {
        let ranks = self.0.len();
        let rank = (1..=ranks)
            .find(|&rank| whole_count(rank) >= fraction * whole_count(ranks))
            .unwrap_or(ranks);
        rank.checked_sub(1)
            .and_then(|index| self.0.get(index))
            .copied()
            .unwrap_or(0.0)
    }

    /// The smallest value. Zero when there are none.
    pub fn smallest(&self) -> f64 {
        self.0.first().copied().unwrap_or(0.0)
    }

    /// The largest value. Zero when there are none.
    pub fn largest(&self) -> f64 {
        self.0.last().copied().unwrap_or(0.0)
    }
}

/// A count as a number to divide by, exact for any count below two to the power of 32.
pub fn whole_count(count: usize) -> f64 {
    u32::try_from(count).map_or_else(|_| f64::from(u32::MAX), f64::from)
}
