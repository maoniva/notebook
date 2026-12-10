use crate::describing::{ControlDescriptions, ControlId, DescribedControls};
use crate::view_tree::kit_app::KitApp;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn views_descriptions(&self) -> ControlDescriptions {
        let descriptions = self.describe_tree_and_overlays();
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
        self.tree.gather_described_controls(&mut described);
        self.tree
            .gather_controls_described_in_overlays(&mut described);
        if cfg!(debug_assertions) {
            self.refuse_ids_described_twice(&described.ids().collect::<Vec<_>>());
        }
        described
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
