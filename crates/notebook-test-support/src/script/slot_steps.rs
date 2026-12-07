use geometry::Rect;
use host_contract::PlatformViewSlot;

use crate::script::drawn_in_steps::{read_rect, written_rect};
use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::words::Values;

/// A platform view slot as a script expects it: which of the platform's views it is for, and the rectangle it gives
/// that view in the app area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpectedSlot {
    pub view: SlotView,
    pub rect: Rect,
}

/// Which of the platform's views a slot is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotView {
    SelectionViews,
    PasteControl,
}

impl SlotView {
    const fn words(self) -> &'static str {
        match self {
            Self::SelectionViews => "selection views",
            Self::PasteControl => "paste control",
        }
    }
}

/// The platform view slots of a frame as a host laid them, each in the app area, and how many surfaces it drew the
/// frame onto.
#[derive(Clone, Debug, PartialEq)]
pub struct LaidSlots {
    /// The slots, from back to front.
    pub slots: Vec<PlatformViewSlot>,
    /// How many surfaces the frame is drawn onto, one under the platform's selection views and perhaps one over them.
    pub surfaces: usize,
}

/// The steps that say where the last frame's platform view slots sit, and how many surfaces it is drawn onto.
pub const SLOT_STEPS: &[(&str, ReadStep)] = &[
    ("expect slots", read_slots),
    ("expect no slot", |_| {
        Ok(Step::Expect(Expectation::Slots(Vec::new())))
    }),
    ("expect surfaces", |values| {
        Ok(Step::Expect(Expectation::Surfaces(
            values.number("a count of surfaces")?,
        )))
    }),
];

fn read_slots(values: &mut Values<'_>) -> Result<Step, String> {
    let mut slots = Vec::new();
    loop {
        let view = if values.next_is("selection") {
            values.exactly("selection")?;
            values.exactly("views")?;
            SlotView::SelectionViews
        } else {
            values.exactly("paste")?;
            values.exactly("control")?;
            SlotView::PasteControl
        };
        values.exactly("at")?;
        slots.push(ExpectedSlot {
            view,
            rect: read_rect(values)?,
        });
        if values.rest_is_empty() {
            return Ok(Step::Expect(Expectation::Slots(slots)));
        }
        values.exactly(",")?;
    }
}

fn said_slots(slots: &[ExpectedSlot]) -> String {
    if slots.is_empty() {
        return "no slot".to_owned();
    }
    let said: Vec<String> = slots
        .iter()
        .map(|slot| format!("{} at {}", slot.view.words(), written_rect(slot.rect)))
        .collect();
    format!("slots {}", said.join(", "))
}

/// Checks the last frame's slots or surfaces, as the host recorded them, against what `step` expects.
///
/// # Errors
///
/// Returns how they differ.
pub fn check_laid_slots(laid: &LaidSlots, step: &Expectation) -> Result<(), String> {
    match step {
        Expectation::Slots(expected) => check_slots(&laid.slots, expected),
        Expectation::Surfaces(expected) if laid.surfaces != *expected => Err(format!(
            "expected {expected} surfaces drawn, but the last frame is drawn onto {}",
            laid.surfaces
        )),
        Expectation::Surfaces(_) => Ok(()),
        other => Err(format!(
            "expected {other:?} of the slots laid, which they cannot tell"
        )),
    }
}

fn check_slots(laid: &[PlatformViewSlot], expected: &[ExpectedSlot]) -> Result<(), String> {
    let found: Vec<ExpectedSlot> = laid
        .iter()
        .map(|slot| ExpectedSlot {
            view: match slot {
                PlatformViewSlot::SelectionViews(_) => SlotView::SelectionViews,
                PlatformViewSlot::PasteControl(_) => SlotView::PasteControl,
            },
            rect: slot.place().rect,
        })
        .collect();
    if found == expected {
        return Ok(());
    }
    Err(format!(
        "expected {}, but the last frame holds {}",
        said_slots(expected),
        said_slots(&found)
    ))
}
