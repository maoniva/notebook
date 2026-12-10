use reactive_values::derived_for_kit;

use crate::view_tree::property::Property;
use crate::view_tree::view::View;

impl<A> View<A> {
    /// The view and the views inside it out of the person's reach while a property's value is true, such as a bar
    /// that is hidden but still drawn fading out.
    ///
    /// They are laid out and drawn as ever, but take no press, scroll, hover or key, so what lies under them takes
    /// those; they are described not at all; a press held on one is let go and sends nothing; and a scroll view
    /// among them stops, with its host's scroller removed, as far along as it was.
    ///
    /// What one of them began before goes on: a drag of a handle, an overlay it opened, and the host's text input a
    /// text field holds.
    #[must_use]
    pub fn out_of_reach_while(mut self, out_of_reach: impl Property<bool>) -> Self {
        self.out_of_reach = Some(derived_for_kit("view out of reach", move || {
            out_of_reach.read_with(|out_of_reach| *out_of_reach)
        }));
        self
    }
}
