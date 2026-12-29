use crate::describing::{ControlId, ControlState, ControlStates, PlaceInSet, Role, ValueSteps};
use crate::view_tree::property::Property;
use crate::view_tree::view::{View, ViewDescription};

/// When the control with the keyboard's focus is described `Focused`, if the view describes it, itself or through its
/// leaf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DescribedFocus {
    /// While the control has the keyboard's focus.
    WithTheKeyboardFocus,
    /// While the control has the keyboard's focus and the window has it too.
    WithTheWindowFocusToo,
}

impl<A> View<A> {
    /// The view described as a `role` labelled by a property's text, with the id of its name and part 0; a view
    /// described as a focus stop's role, such as a button, is one of the stops the keyboard's focus moves among.
    #[must_use]
    pub fn describe(self, role: Role, label: impl Property<String>) -> Self {
        self.described_by(move || role, move || label.read_with(Clone::clone))
    }

    #[must_use]
    pub(crate) fn described_by(
        mut self,
        role: impl Fn() -> Role + 'static,
        label: impl Fn() -> String + 'static,
    ) -> Self {
        self.description = Some(ViewDescription {
            role: Box::new(role),
            label: Box::new(label),
            value: None,
            states: ControlStates::NONE,
            states_from: None,
            place_in_set_from: None,
            steps_from: None,
            where_shown: false,
        });
        self
    }

    /// The described view described at the part of it that the views around it leave showing, the app area cut by each
    /// clipping view and scroll view around it, and not at all while that part has no width or height, as a pane panned
    /// partly out of sight or a heading scrolled away. The view's drawn rectangle is cut by that area as laid out. An
    /// offset, a scroll's among them, moves a view's drawn rectangle with its laid-out one, so the two differ only by
    /// rounding to device pixels: at most half of one for the view and for each layer around it. A group that is scaled
    /// or turned is described and cut as if it were neither.
    ///
    /// # Panics
    ///
    /// On a view not yet described with [`Self::describe`].
    #[must_use]
    pub const fn described_where_shown(mut self) -> Self {
        self.description
            .as_mut()
            .expect("a view is described before where it is described")
            .where_shown = true;
        self
    }

    /// The control with the keyboard's focus, when the view describes it, itself or through its leaf, marked `Focused`
    /// by the kit only while the window has the keyboard's focus too, as a text area whose caret shows only then; a
    /// `Focused` the view or its leaf sets itself stays, and the views inside it keep their own rule. The keyboard's
    /// focus, its keys and its ring are as for any view. The kit follows the window's focus from the host's
    /// `WindowFocus` events, without it until the first.
    #[must_use]
    pub const fn described_focused_with_window(mut self) -> Self {
        self.described_focus = DescribedFocus::WithTheWindowFocusToo;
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

    /// The described view's place in a set of controls the plain function gives of a property's value, read when the
    /// kit describes it, such as a group that is one of the notebook's notes.
    ///
    /// # Panics
    ///
    /// On a view not yet described with [`Self::describe`].
    #[must_use]
    pub fn describe_place_in_set_from<T: 'static>(
        mut self,
        source: impl Property<T>,
        place_in_set: fn(&T) -> Option<PlaceInSet>,
    ) -> Self {
        self.description
            .as_mut()
            .expect("a view is described before its place in a set is")
            .place_in_set_from = Some(Box::new(move || source.read_with(place_in_set)));
        self
    }

    /// The view and the views inside it described inside `parent`, a control described elsewhere, such as by another
    /// view, in place of the described view around it.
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

    /// Which way the described view's value can go a step, a property read when the kit describes it, such as a
    /// slider's.
    ///
    /// # Panics
    ///
    /// On a view not yet described with [`Self::describe`].
    #[must_use]
    pub fn describe_steps(mut self, steps: impl Property<ValueSteps>) -> Self {
        self.description
            .as_mut()
            .expect("a view is described before its steps are")
            .steps_from = Some(Box::new(move || steps.read_with(|steps| *steps)));
        self
    }
}
