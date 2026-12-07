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

/// The steps that say where the last frame's platform view slots sit, and how many stretches between them draw
/// something.
pub const SLOT_STEPS: &[(&str, ReadStep)] = &[
    ("expect slots", read_slots),
    ("expect no slot", |_| {
        Ok(Step::Expect(Expectation::Slots(Vec::new())))
    }),
    ("expect stretches", |values| {
        Ok(Step::Expect(Expectation::Stretches(
            values.number("a count of stretches")?,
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

/// Checks the last frame's slots, as the host recorded them, against `expected`, in drawing order.
///
/// # Errors
///
/// Returns how they differ.
pub fn check_slots(laid: &[PlatformViewSlot], expected: &[ExpectedSlot]) -> Result<(), String> {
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
