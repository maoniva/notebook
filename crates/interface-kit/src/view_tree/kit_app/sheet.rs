use drawing::{DisplayItem, DisplayList};
use geometry::Point;
use host_contract::{Frame, HostRequest, PasteControl, SheetArea, SheetFrame, Sheets};

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::layer::FrameDrawing;
use crate::view_tree::node::{Node, ParentPlace};
use crate::view_tree::view::PageBehindSheet;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn ask_for_the_sheet_wanted(&mut self) {
        let host_shows_sheets =
            (self.host_state.state()).is_some_and(|state| state.abilities.sheets == Sheets::Shown);
        let wanted = host_shows_sheets
            .then(|| self.tree.sheet_wanted())
            .flatten();
        if wanted == self.host_state.sheet_asked() {
            return;
        }
        let request = wanted.map_or(HostRequest::CloseSheet, |sheet| HostRequest::ShowSheet {
            height: sheet.height,
        });
        self.requests.request(request);
        self.host_state.note_sheet_asked(wanted);
        self.want_frame();
    }

    pub(super) fn close_dismissed_sheet(&mut self) -> bool {
        let Some(dismissed) = self.host_state.sheet_asked() else {
            return false;
        };
        self.host_state.note_sheet_asked(None);
        if let Some(close) = self.tree.closing_action_of_sheet_at(dismissed.path) {
            self.requests.send(close);
        }
        true
    }

    pub(super) fn text_input_leaf_lies_in_sheet(&self) -> bool {
        self.overlay_with_text_input_leaf()
            .is_some_and(Node::lies_in_sheet)
    }

    pub(super) fn draw_sheet(
        &mut self,
        app_area: &FrameDrawing,
        paste_control: PasteControl,
    ) -> Option<SheetFrame> {
        let area = self.host_state.sheet()?;
        let frame = FrameDrawing {
            shown_area: area.place(),
            ..*app_area
        };
        let mut display_list = DisplayList::new();
        let mut paste_control_slot = None;
        self.tree.visit_mounted_overlays_mut(&mut |overlay| {
            if overlay.lies_in_sheet() {
                display_list.push(DisplayItem::Group(overlay.overlay_group(&frame)));
                if paste_control_slot.is_none() {
                    paste_control_slot = overlay.paste_control_slot(paste_control);
                }
            }
        });
        if let Some(slot) = paste_control_slot {
            display_list.push(DisplayItem::PlatformViewSlot(
                SheetArea::slot_from_app_area_coordinates(slot),
            ));
        }
        (!display_list.items().is_empty()).then_some(SheetFrame {
            size: area.size,
            display_list,
        })
    }

    pub(super) fn lies_on_a_page_that_only_scrolls(&self, point: Point) -> bool {
        self.host_state.sheet_asked().is_some()
            && !SheetArea::is_place_of(point)
            && self.tree.page_behind_the_sheet() == Some(PageBehindSheet::OnlyScrolls)
            && !self.overlay_of_views_holds(point)
    }

    pub(super) fn place_in_sheet(&self, scale: f32) -> Option<ParentPlace> {
        let area = self.host_state.sheet()?;
        Some(ParentPlace::of_area(
            area.place(),
            scale,
            self.host_state.in_sheet()?,
        ))
    }

    pub(super) fn kept_frame_for_this_sheet(&self, kept: &Frame) -> Frame {
        let size = self.host_state.sheet().map(|sheet| sheet.size);
        let mut frame = kept.clone();
        frame.sheet = frame.sheet.filter(|drawn| Some(drawn.size) == size);
        frame
    }
}
