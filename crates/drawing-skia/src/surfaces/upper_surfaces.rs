use skia_safe::IRect;

use super::list_parts::OnSurface;

const UPPER_SURFACES_ALLOWED: usize = 4;

/// The upper surfaces of a frame as its drawing is placed on them, unit by unit from back to front.
#[derive(Debug)]
pub struct UpperSurfaces {
    surfaces: Vec<InkOnSurface>,
    size_step: i32,
}

/// The drawing on one upper surface, in device pixels.
#[derive(Debug)]
pub struct InkOnSurface {
    /// How many of the platform's views, counted from the back, the surface lies over.
    pub views_under: usize,
    /// The smallest rectangle that holds all of its ink.
    pub ink: IRect,
    units: Vec<(usize, IRect)>,
}

impl InkOnSurface {
    fn meets(&self, ink: &IRect) -> bool {
        IRect::intersects(&self.ink, ink)
            && (self.units.iter()).any(|(_, unit)| IRect::intersects(unit, ink))
    }

    fn take(&mut self, other: Self) {
        self.ink = IRect::join(&self.ink, &other.ink);
        self.units.extend(other.units);
    }
}

impl UpperSurfaces {
    /// None yet, each to be as large as its ink with its sides rounded up to steps of `size_step` device pixels.
    pub const fn sized_in_steps_of(size_step: i32) -> Self {
        Self {
            surfaces: Vec::new(),
            size_step,
        }
    }

    /// How many device pixels wide and tall a surface that holds `ink` is.
    pub const fn size_that_holds(&self, ink: &IRect) -> (i32, i32) {
        (self.rounded_up(ink.width()), self.rounded_up(ink.height()))
    }

    const fn rounded_up(&self, side: i32) -> i32 {
        (side + self.size_step - 1) / self.size_step * self.size_step
    }

    /// Puts `unit`, drawn after `views_behind`, on the lowest surface that keeps it over what its `ink` meets: on none
    /// of these, which leaves it to the main surface, where it meets neither a view nor drawing on an upper surface.
    pub fn place(&mut self, unit: usize, ink: IRect, views_behind: &[Option<IRect>]) {
        let over_views = views_behind
            .iter()
            .rposition(|view| view.is_some_and(|view| IRect::intersects(&view, &ink)))
            .map_or(0, |last_met| last_met + 1);
        let met: Vec<usize> = (0..self.surfaces.len())
            .filter(|index| self.surfaces[*index].meets(&ink))
            .collect();
        let views_under = (met.iter())
            .map(|index| self.surfaces[*index].views_under)
            .fold(over_views, usize::max);
        if views_under == 0 {
            return;
        }
        let mut placed = InkOnSurface {
            views_under,
            ink,
            units: vec![(unit, ink)],
        };
        for index in met.into_iter().rev() {
            if self.surfaces[index].views_under == views_under {
                placed.take(self.surfaces.remove(index));
            }
        }
        self.surfaces.push(placed);
    }

    /// Joins surfaces over the same views, the two whose room grows least by it first: those that take no more room
    /// joined than apart, and others while there are more than a frame may have. Then puts them in order from back to
    /// front.
    pub fn join_near_ones_and_those_past_the_limit(&mut self) {
        while let Some((growth, first, second)) = self.pair_that_grows_least() {
            if growth > 0 && !self.are_too_many() {
                break;
            }
            let joined = self.surfaces.remove(second);
            self.surfaces[first].take(joined);
        }
        (self.surfaces).sort_by_key(|surface| {
            let first_unit = surface.units.iter().map(|(unit, _)| *unit).min();
            (surface.views_under, first_unit)
        });
    }

    /// Whether there are more than a frame may have.
    pub const fn are_too_many(&self) -> bool {
        self.surfaces.len() > UPPER_SURFACES_ALLOWED
    }

    /// The surfaces, from back to front once [`Self::join_near_ones_and_those_past_the_limit`] has run.
    pub fn back_to_front(&self) -> &[InkOnSurface] {
        &self.surfaces
    }

    /// The surface each of `units` units is on, an upper one by its place among [`Self::back_to_front`].
    pub fn surface_of_units(&self, units: usize) -> Vec<OnSurface> {
        let mut surface_of_units = vec![OnSurface::Main; units];
        for (index, surface) in self.surfaces.iter().enumerate() {
            for (unit, _) in &surface.units {
                surface_of_units[*unit] = OnSurface::Upper(index);
            }
        }
        surface_of_units
    }

    fn pair_that_grows_least(&self) -> Option<(i64, usize, usize)> {
        let surfaces = &self.surfaces;
        (0..surfaces.len())
            .flat_map(|second| (0..second).map(move |first| (first, second)))
            .filter(|(first, second)| surfaces[*first].views_under == surfaces[*second].views_under)
            .map(|(first, second)| {
                let (one, other) = (&surfaces[first].ink, &surfaces[second].ink);
                let growth = self.room_for(&IRect::join(one, other))
                    - self.room_for(one)
                    - self.room_for(other);
                (growth, first, second)
            })
            .min()
    }

    fn room_for(&self, ink: &IRect) -> i64 {
        let (width, height) = self.size_that_holds(ink);
        i64::from(width) * i64::from(height)
    }
}
