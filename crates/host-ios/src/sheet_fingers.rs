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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Across,
    Along,
}

#[derive(Debug)]
struct SheetFinger {
    id: usize,
    went_down_at: Point,
    way: Option<Way>,
    kind: HitKind,
    keeps_every_pan: bool,
    over_a_scroller_up_and_down: bool,
    on_the_text: bool,
}

impl SheetFingers {
    /// Notes finger `id` going down at `place`, where the app answers `kind`, over those of the sheet's scrollers that
    /// scroll along `axes_of_scrollers`. A control over a scroller lets a pan take the finger from it, as a button in a
    /// list does.
    pub fn went_down(
        &mut self,
        id: usize,
        place: Point,
        kind: HitKind,
        axes_of_scrollers: &[ScrollAxis],
    ) {
        self.lifted(id);
        self.fingers.push(SheetFinger {
            id,
            went_down_at: place,
            way: None,
            kind,
            keeps_every_pan: match kind {
                HitKind::Toolbar | HitKind::KeepsPans | HitKind::SelectionHandle => true,
                HitKind::Control => axes_of_scrollers.is_empty(),
                _ => false,
            },
            over_a_scroller_up_and_down: axes_of_scrollers.contains(&ScrollAxis::Vertical),
            on_the_text: false,
        });
    }

    /// Notes that finger `id`, which is down, went down on the sheet's text input view, which passes it to the app
    /// itself.
    pub fn note_on_the_text(&mut self, id: usize) {
        if let Some(finger) = self.fingers.iter_mut().find(|finger| finger.id == id) {
            finger.on_the_text = true;
        }
    }

    /// Whether the sheet's view passes finger `id` to the app as `UIKit` tells of it. A view hands what it does not
    /// take on to the view around it, so `UIKit` tells the sheet's view of a finger on the text as well.
    #[must_use]
    pub fn sheet_passes_on(&self, id: usize) -> bool {
        !(self.fingers.iter()).any(|finger| finger.id == id && finger.on_the_text)
    }

    /// Notes finger `id` at `place`.
    pub fn moved(&mut self, id: usize, place: Point) {
        let Some(finger) = self.fingers.iter_mut().find(|finger| finger.id == id) else {
            return;
        };
        let across = (place.x - finger.went_down_at.x).abs();
        let along = (place.y - finger.went_down_at.y).abs();
        if finger.way.is_none() && across.max(along) >= TRAVEL_THAT_TELLS {
            finger.way = Some(if across > along {
                Way::Across
            } else {
                Way::Along
            });
        }
    }

    /// Notes finger `id` lifting, or being cancelled.
    pub fn lifted(&mut self, id: usize) {
        self.fingers.retain(|finger| finger.id != id);
    }

    /// Whether the platform's own drag of the sheet may begin now. Over a scroller that scrolls up and down it may not:
    /// `UIKit` drags the sheet by that scroller's pan once its content is at its top, and may ask for its own drag
    /// first, which would take the finger from the scrolling. No scroller's pan begins on text.
    #[must_use]
    pub fn let_the_sheet_be_dragged(&self) -> bool {
        !(self.fingers.iter()).any(|finger| {
            let scroller_pans = finger.over_a_scroller_up_and_down && !finger.on_the_text;
            finger.keeps_every_pan || finger.way == Some(Way::Across) || scroller_pans
        })
    }

    /// Whether the pan of a scroller in the sheet that scrolls along `axis` may begin now. One that scrolls up and down
    /// leaves a control the finger that has gone across it, such as a slider's.
    #[must_use]
    pub fn let_a_scroller_pan(&self, axis: ScrollAxis) -> bool {
        !self.fingers.iter().any(|finger| {
            let on_control = matches!(finger.kind, HitKind::Control | HitKind::ControlLettingPans);
            let drags_control_across = on_control && finger.way == Some(Way::Across);
            finger.keeps_every_pan || (axis == ScrollAxis::Vertical && drags_control_across)
        })
    }
}
