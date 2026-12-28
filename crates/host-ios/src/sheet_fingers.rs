use geometry::Point;

const TRAVEL_THAT_TELLS: f32 = 6.0;

/// The fingers on the platform sheet, and whether the platform may drag the sheet with them.
///
/// A finger's way is told once it has travelled far enough. One that goes mostly sideways is the app's from then until
/// it lifts, so that a slider dragged across and then down does not close the sheet.
#[derive(Debug, Default)]
pub struct SheetFingers {
    fingers: Vec<SheetFinger>,
}

#[derive(Debug)]
struct SheetFinger {
    id: usize,
    went_down_at: Point,
    way_told: bool,
    keeps_sheet: bool,
}

impl SheetFingers {
    /// Notes finger `id` going down at `place`, where the app lets a pan begin or keeps it, as `lets_pans_begin` says.
    pub fn went_down(&mut self, id: usize, place: Point, lets_pans_begin: bool) {
        self.lifted(id);
        self.fingers.push(SheetFinger {
            id,
            went_down_at: place,
            way_told: false,
            keeps_sheet: !lets_pans_begin,
        });
    }

    /// Notes finger `id` at `place`.
    pub fn moved(&mut self, id: usize, place: Point) {
        let Some(finger) = self.fingers.iter_mut().find(|finger| finger.id == id) else {
            return;
        };
        let across = (place.x - finger.went_down_at.x).abs();
        let along = (place.y - finger.went_down_at.y).abs();
        if !finger.way_told && across.max(along) >= TRAVEL_THAT_TELLS {
            finger.way_told = true;
            finger.keeps_sheet |= across > along;
        }
    }

    /// Notes finger `id` lifting, or being cancelled.
    pub fn lifted(&mut self, id: usize) {
        self.fingers.retain(|finger| finger.id != id);
    }

    /// Whether the platform's drag of the sheet may begin now.
    #[must_use]
    pub fn let_the_sheet_be_dragged(&self) -> bool {
        !self.fingers.iter().any(|finger| finger.keeps_sheet)
    }
}
