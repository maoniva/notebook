use geometry::Size;
use host_contract::{
    App, EventOutcome, HostEventKind, RequestId, SegmentedControls, ServiceRequest, ServiceResult,
    SlotKey,
};

use super::TestHost;

/// The size of the stand-in for the platform's segmented control, whatever it shows.
pub const PLATFORM_SEGMENTED_CONTROL_SIZE: Size = Size::new(200.0, 32.0);

impl<A: App> TestHost<A> {
    /// Chooses a segment, by its place from 0, in the platform's segmented control at the last frame's slot `control`.
    ///
    /// # Panics
    ///
    /// Panics if the last frame has no such control, or it has no such segment.
    pub fn choose_platform_segment(&mut self, control: SlotKey, segment: usize) -> EventOutcome {
        let shows_segment = (self.last_slots().iter())
            .chain(self.last_slots_in_sheet())
            .filter(|laid| laid.key == control)
            .filter_map(|laid| laid.segmented_control_content())
            .any(|content| segment < content.segments.len());
        assert!(
            shows_segment,
            "the last frame lays no segmented control of the platform's with a segment {segment} at {control:?}"
        );
        self.deliver(HostEventKind::PlatformSegmentChosen { control, segment })
    }

    pub(super) fn keep_segmented_control_to_measure(
        &mut self,
        id: RequestId,
        service: &ServiceRequest,
    ) {
        if matches!(service, ServiceRequest::MeasureSegmentedControl { .. }) {
            assert_eq!(
                self.state.abilities.segmented_controls,
                SegmentedControls::Platform,
                "the app asked a host with no segmented control of the platform's to measure one"
            );
            self.segmented_controls_to_measure.push(id);
        }
    }

    pub(super) fn answer_with_sizes_of_segmented_controls(&mut self) {
        while let Some(id) = self.segmented_controls_to_measure.pop() {
            self.answer_service(
                id,
                ServiceResult::SegmentedControlMeasured(PLATFORM_SEGMENTED_CONTROL_SIZE),
            );
        }
    }
}
