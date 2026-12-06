use crate::describing::{ControlId, ControlState, ControlStates, Role};
use crate::view_tree::property::Property;
use crate::view_tree::view::{View, ViewDescription};

impl<A> View<A> {
    /// The view described as a `role` labelled by a property's text, with the id of its name and part 0; a view
    /// described as a focus stop's role, such as a button, is one of the stops the keyboard's focus moves among.
    #[must_use]
    pub fn describe(mut self, role: Role, label: impl Property<String>) -> Self {
        self.description = Some(ViewDescription {
            role,
            label: Box::new(move || label.read_with(Clone::clone)),
            value: None,
            states: ControlStates::NONE,
            states_from: None,
        });
        self
    }

    /// The described view said to be in `state` too, such as a destructive button.
    ///
    /// # Panics
    ///
    /// On a view not yet described with [`Self::describe`].
    #[must_use]
    pub const fn describe_state(mut self, state: ControlState) -> Self {
        let description = self
            .description
            .as_mut()
            .expect("a view is described before its states are");
        description.states = description.states.with(state);
        self
    }

    /// The described view said to be in the states a plain function gives of a property's value too, read when the kit
    /// describes it, such as a menu button expanded while its menu is open.
    ///
    /// # Panics
    ///
    /// On a view not yet described with [`Self::describe`].
    #[must_use]
    pub fn describe_states_from<T: 'static>(
        mut self,
        source: impl Property<T>,
        states: fn(&T) -> ControlStates,
    ) -> Self {
        let description = self
            .description
            .as_mut()
            .expect("a view is described before its states are");
        description.states_from = Some(Box::new(move || source.read_with(states)));
        self
    }

    /// The view and the views inside it described inside `parent`, a control described elsewhere, such as by a wrapped
    /// control, in place of the described view around it.
    #[must_use]
    pub const fn describe_in(mut self, parent: ControlId) -> Self {
        self.described_place.group = Some(parent);
        self
    }

    /// The view and the views inside it described, and so reached by the keyboard's focus, before its siblings,
    /// though it is still drawn over the siblings before it in the tree, such as a search field over the rows a list
    /// scrolls under it.
    #[must_use]
    pub const fn described_before_siblings(mut self) -> Self {
        self.described_place.before_siblings = true;
        self
    }

    /// The described view's value, such as a list row's second line, a property's text read when the kit describes it.
    ///
    /// # Panics
    ///
    /// On a view not yet described with [`Self::describe`].
    #[must_use]
    pub fn describe_value(mut self, value: impl Property<String>) -> Self {
        self.description
            .as_mut()
            .expect("a view is described before its value is")
            .value = Some(Box::new(move || value.read_with(Clone::clone)));
        self
    }
}
