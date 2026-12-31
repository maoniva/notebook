use host_contract::{App, EventOutcome, Frame, HostEventKind, HostTime, LaidPlatformView, SlotKey};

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
    by_area: Vec<(SlotArea, Vec<LaidPlatformView>)>,
}

impl SlotsFollowing {
    pub(super) fn follow(&mut self, frame: &Frame) {
        self.set(SlotArea::App, frame.display_list.slots());
        if let Some(sheet) = &frame.sheet {
            self.set(SlotArea::Sheet, sheet.display_list.slots());
        }
    }

    pub(super) fn forget(&mut self, area: SlotArea) {
        self.by_area.retain(|(known, _)| *known != area);
    }

    fn set(&mut self, area: SlotArea, slots: Vec<LaidPlatformView>) {
        match self.by_area.iter_mut().find(|(known, _)| *known == area) {
            Some((_, laid)) => *laid = slots,
            None => self.by_area.push((area, slots)),
        }
    }

    fn in_area(&self, area: SlotArea) -> &[LaidPlatformView] {
        (self.by_area.iter())
            .find(|(known, _)| *known == area)
            .map_or(&[], |(_, slots)| slots)
    }
}

impl<A: App> ScrollerHost<A> {
    /// The slots for the platform's views the last frame laid, each with the area it lies in: the app area's from back
    /// to front, then the sheet's. A frame that drew no sheet leaves the sheet its slots, as it leaves it its picture,
    /// until the app is told that the sheet is gone.
    pub fn slots(&self) -> Vec<SlotInArea> {
        (self.slots.by_area.iter())
            .flat_map(|(area, slots)| {
                slots.iter().map(|slot| SlotInArea {
                    area: *area,
                    slot: slot.clone(),
                })
            })
            .collect()
    }

    /// Whether `area` shows, which the app area always does.
    pub const fn shows_area(&self, area: SlotArea) -> bool {
        match area {
            SlotArea::App => true,
            SlotArea::Sheet => self.state().sheet.is_some(),
        }
    }

    /// The platform's views the host lays by their slots in `area`, among [`Self::slots`], from back to front: all but the
    /// selection views, which the platform places itself.
    pub fn views_in_place(&self, area: SlotArea) -> Vec<LaidPlatformView> {
        (self.slots.in_area(area).iter())
            .filter(|laid| laid.view.is_laid_by_host())
            .cloned()
            .collect()
    }

    /// Tells the app that the person chose a segment, by its place from 0, in the platform's segmented control at the slot
    /// `control`.
    pub fn choose_platform_segment(
        &mut self,
        control: SlotKey,
        segment: usize,
        now: HostTime,
    ) -> EventOutcome {
        self.deliver(
            now,
            HostEventKind::PlatformSegmentChosen { control, segment },
        )
    }
}
