use drawing::{Colour, PasteControlColours, PlatformView};
use reactive_values::derived_for_kit;

use crate::view_tree::property::Property;
use crate::view_tree::view::View;

/// A view of the platform's that lies over a view of the app's, and whether it takes presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlatformViewInPlace {
    pub view: PlatformView,
    pub takes_presses: bool,
}

/// How the platform's paste control looks over a view of the app's, whose place, clips, opacity and scaling it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasteControlLook {
    /// The colour of its word.
    pub ink: Colour,
    /// The colour behind its word, opaque.
    pub fill: Colour,
    /// It takes a press, while the view it lies over is within the person's reach.
    pub takes_presses: bool,
}

impl<A> View<A> {
    /// The view with the platform's paste control over it, in the look a property gives, such as a bar's button.
    ///
    /// The control lies over the view and what is inside it, and under what the tree draws after the view. It is moved,
    /// clipped, scaled and faded with the view by every view around it, as any scroll or animation leaves them in the
    /// same frame, and none of them may turn. There is no control on a host whose paste control is not the platform's,
    /// while no part of the view shows, or while the look is `None`.
    #[must_use]
    pub fn platform_paste_control_over(
        self,
        look: impl Property<Option<PasteControlLook>>,
    ) -> Self {
        self.platform_view_over(look, |look| PlatformViewInPlace {
            view: PlatformView::PasteControl(PasteControlColours {
                ink: look.ink,
                fill: look.fill,
            }),
            takes_presses: look.takes_presses,
        })
    }

    fn platform_view_over<P: Copy + 'static>(
        mut self,
        shown: impl Property<Option<P>>,
        in_place: fn(P) -> PlatformViewInPlace,
    ) -> Self {
        self.keep_animated(&shown);
        self.laid_in_place = Some(derived_for_kit("platform view", move || {
            shown.read_with(|shown| shown.map(in_place))
        }));
        self
    }
}
