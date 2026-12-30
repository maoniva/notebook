use host_contract::PointerPhase;
use objc2::DefinedClass;
use objc2::rc::{Retained, Weak};
use objc2_core_foundation::CGPoint;
use objc2_foundation::NSSet;
use objc2_ui_kit::{UIEvent, UITouch};

use super::TextInputView;
use crate::platform_sheet::SheetView;
use crate::text_input_place::TextInputPlace;

impl TextInputView {
    pub(super) fn sheet(&self) -> Option<Retained<SheetView>> {
        self.ivars().sheet.as_ref().and_then(Weak::load)
    }

    pub(super) fn leaves_finger_to_sheet(&self, place: CGPoint) -> bool {
        self.place() == TextInputPlace::SheetArea && !self.text_gestures_may_begin_at(place)
    }

    pub(super) fn send_ends_then_tell_sheet_they_lifted(
        &self,
        touches: &NSSet<UITouch>,
        event: Option<&UIEvent>,
        phase: PointerPhase,
    ) {
        self.touches_up(touches, event, phase == PointerPhase::Cancel);
        self.tell_sheet_of_fingers(touches, phase);
    }

    pub(super) fn tell_sheet_of_fingers(&self, touches: &NSSet<UITouch>, phase: PointerPhase) {
        if let Some(sheet) = self.sheet() {
            sheet.follow_fingers_on_text(touches, phase);
        }
    }
}
