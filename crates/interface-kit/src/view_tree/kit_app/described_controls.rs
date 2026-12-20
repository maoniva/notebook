use std::ops::ControlFlow;

use crate::describing::{ControlDescriptions, ControlId, DescribedControls};
use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn focus_stops(&self) -> ControlDescriptions {
        let descriptions = self.open_overlay_of_views().map_or_else(
            || self.describe_tree_and_overlays(),
            |overlay| {
                let mut descriptions = ControlDescriptions::default();
                overlay.describe(None, self.keyboard_and_window_focus(), &mut descriptions);
                descriptions
            },
        );
        if cfg!(debug_assertions) {
            let ids: Vec<ControlId> = (descriptions.as_slice().iter())
                .map(|description| description.id)
                .collect();
            self.refuse_ids_described_twice(&ids);
        }
        descriptions
    }

    pub(super) fn described_controls(&self) -> DescribedControls {
        let mut described = DescribedControls::default();
        let _ = self.visit_described_controls(|id, is_disabled| {
            described.push(id, is_disabled());
            ControlFlow::Continue(())
        });
        if cfg!(debug_assertions) {
            self.refuse_ids_described_twice(&described.ids().collect::<Vec<_>>());
        }
        described
    }

    pub(super) fn describes_enabled(&self, control: ControlId) -> bool {
        self.visit_described_controls(|id, is_disabled| {
            if id == control && !is_disabled() {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .is_break()
    }

    fn visit_described_controls(
        &self,
        mut visit: impl FnMut(ControlId, &dyn Fn() -> bool) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.tree.visit_described_controls(&mut visit)?;
        self.tree.visit_controls_described_in_overlays(&mut visit)
    }

    fn refuse_ids_described_twice(&self, ids: &[ControlId]) {
        let main = self.focus.main();
        let first_inside_root = usize::from(self.tree.is_described());
        assert!(
            !ids.iter().skip(first_inside_root).any(|id| *id == main),
            "a view inside the root describes the control `{}` part {}, the root's own id and the keyboard focus's \
             main control: a described view needs a name of its own",
            main.control,
            main.part
        );
        for (place, id) in ids.iter().enumerate() {
            assert!(
                !ids[..place].contains(id),
                "two views describe the control `{}` part {}: a described view needs a name of its own",
                id.control,
                id.part
            );
        }
    }
}
