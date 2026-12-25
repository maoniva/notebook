use super::NotebookApp;

/// The stamps of the last changes of the model's composition and search text, of the settings in effect and of the
/// info sidebar's notes and look, each from its reactive value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeptValuesChangedAt {
    /// The stamp of the model's `composition`.
    pub composition: u64,
    /// The stamp of the model's `search_text`.
    pub search_text: u64,
    /// The stamp of the settings in effect in the current notebook.
    pub settings_in_effect: u64,
    /// The stamp of the info sidebar's notes.
    pub info_sidebar_notes: u64,
    /// The stamp of the info sidebar's look.
    pub info_sidebar_look: u64,
}

impl NotebookApp {
    /// The stamps of the last changes of the values stamped from fields the app keeps that are not `Copy`. Only tests
    /// call it: a frame looks the same whether an equal value was written again or not, so only a stamp shows that a
    /// value is written only when it changed.
    #[must_use]
    pub fn kept_values_changed_at(&self) -> KeptValuesChangedAt {
        let values = self.kit.values();
        KeptValuesChangedAt {
            composition: values.interface.composition.changed_at(),
            search_text: values.interface.search_text.changed_at(),
            settings_in_effect: values.settings.in_effect.changed_at(),
            info_sidebar_notes: values.info_sidebar_notes.changed_at(),
            info_sidebar_look: values.info_sidebar_look.changed_at(),
        }
    }

    /// The stamp of the last change of the settings the notebook view is laid out at. Only tests call it: a change of
    /// the mode draws the notebook view again in its colours, so no frame shows that they were left alone.
    #[must_use]
    pub fn layout_settings_changed_at(&self) -> u64 {
        self.kit.values().settings.layout_settings.changed_at()
    }
}
