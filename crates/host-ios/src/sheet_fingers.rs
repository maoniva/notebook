use geometry::Point;
use host_contract::{HitKind, ScrollAxis};

const TRAVEL_THAT_TELLS: f32 = 6.0;

/// The fingers on the platform sheet, and whether the platform may drag the sheet or scroll what it holds with them.
///
/// A finger's way is told once it has travelled far enough. One that goes mostly sideways never drags the sheet
/// from then until it lifts, so that a slider dragged across and then down does not close it.
#[derive(Debug, Default)]
pub struct SheetFingers {
    fingers: Vec<SheetFinger>,
}

#[derive(Debug)]
struct SheetFinger {
    id: usize,
    went_down_at: Point,
    way_told: bool,
    went_across: bool,
    kind: HitKind,
    keeps_every_pan: bool,
}

impl SheetFingers {
    /// Notes finger `id` going down at `place`, where the app answers `kind`, over a scroller of the sheet's or not. A
    /// control over a scroller lets a pan take the finger from it, as a button in a list does.
    pub fn went_down(&mut self, id: usize, place: Point, kind: HitKind, over_scroller: bool) {
        self.lifted(id);
        self.fingers.push(SheetFinger {
            id,
            went_down_at: place,
            way_told: false,
            went_across: false,
            kind,
            keeps_every_pan: match kind {
                HitKind::Toolbar | HitKind::KeepsPans => true,
                HitKind::Control => !over_scroller,
                _ => false,
            },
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
            finger.went_across = across > along;
        }
    }

    /// Notes finger `id` lifting, or being cancelled.
    pub fn lifted(&mut self, id: usize) {
        self.fingers.retain(|finger| finger.id != id);
    }

    /// Whether the platform's drag of the sheet may begin now.
    #[must_use]
    pub fn let_the_sheet_be_dragged(&self) -> bool {
        !(self.fingers.iter()).any(|finger| finger.keeps_every_pan || finger.went_across)
    }

    /// Whether the pan of a scroller in the sheet that scrolls along `axis` may begin now. One that scrolls up and down
    /// leaves a control the finger that has gone across it, such as a slider's.
    #[must_use]
    pub fn let_a_scroller_pan(&self, axis: ScrollAxis) -> bool {
        !self.fingers.iter().any(|finger| {
            let on_control = matches!(finger.kind, HitKind::Control | HitKind::ControlLettingPans);
            let drags_control_across = on_control && finger.went_across;
            finger.keeps_every_pan || (axis == ScrollAxis::Vertical && drags_control_across)
        })
    }
}
