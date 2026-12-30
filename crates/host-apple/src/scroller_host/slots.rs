use host_contract::{App, Frame, LaidPlatformView};

use super::ScrollerHost;

/// The area whose display list holds a platform view slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotArea {
    /// The app area, under the window's own view.
    App,
    /// The inside of the platform sheet.
    Sheet,
}

/// A view of the platform's at its slot, and the area it lies in.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotInArea {
    /// The area, in whose view the caller places the slot's view.
    pub area: SlotArea,
    /// The view as its slot lays it, with 0 0 at the area's own top left corner, also in the sheet.
    pub slot: LaidPlatformView,
}

#[derive(Debug, Default)]
pub(super) struct SlotsFollowing {
    in_app_area: Vec<LaidPlatformView>,
    in_sheet: Vec<LaidPlatformView>,
}

impl SlotsFollowing {
    pub(super) fn follow(&mut self, frame: &Frame) {
        self.in_app_area = frame.display_list.slots();
        if let Some(sheet) = &frame.sheet {
            self.in_sheet = sheet.display_list.slots();
        }
    }

    pub(super) fn forget_sheet(&mut self) {
        self.in_sheet.clear();
    }

    fn in_area(&self, area: SlotArea) -> &[LaidPlatformView] {
        match area {
            SlotArea::App => &self.in_app_area,
            SlotArea::Sheet => &self.in_sheet,
        }
    }
}

impl<A: App> ScrollerHost<A> {
    /// The slots for the platform's views the last frame laid, each with the area it lies in: the app area's from back
    /// to front, then the sheet's. A frame that drew no sheet leaves the sheet its slots, as it leaves it its picture,
    /// until the app is told that the sheet is gone.
    pub fn slots(&self) -> Vec<SlotInArea> {
        [SlotArea::App, SlotArea::Sheet]
            .into_iter()
            .flat_map(|area| {
                let slots = self.slots.in_area(area).iter();
                slots.map(move |slot| SlotInArea {
                    area,
                    slot: slot.clone(),
                })
            })
            .collect()
    }

    /// The platform's paste controls in `area`, among [`Self::slots`], from back to front.
    pub fn paste_controls(&self, area: SlotArea) -> Vec<LaidPlatformView> {
        (self.slots.in_area(area).iter())
            .filter(|laid| laid.paste_control_colours().is_some())
            .cloned()
            .collect()
    }
}
