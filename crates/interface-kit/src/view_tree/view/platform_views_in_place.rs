use std::sync::Arc;

use drawing::{PasteControlColours, PlatformView, SegmentedControlContent};
use reactive_values::derived_for_kit;

use crate::view_tree::property::Property;
use crate::view_tree::view::View;

/// A view of the platform's that lies over a view of the app's, and whether it takes presses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformViewInPlace {
    pub view: PlatformView,
    pub takes_presses: bool,
}

/// How the platform's paste control looks over a view of the app's, whose place, clips, opacity and scaling it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasteControlLook {
    /// The colours of its word and of what is behind it.
    pub colours: PasteControlColours,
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
            view: PlatformView::PasteControl(look.colours),
            takes_presses: look.takes_presses,
        })
    }

    /// The view with the platform's segmented control over it, showing what the property says. It lies there as
    /// [`Self::platform_paste_control_over`] says of that control, on a host that lays segmented controls of the
    /// platform's. What the person chooses in it goes to the view's leaf, as a platform event.
    #[must_use]
    pub(crate) fn platform_segmented_control_over(
        self,
        content: impl Property<Option<Arc<SegmentedControlContent>>>,
    ) -> Self {
        self.platform_view_over(content, |content| PlatformViewInPlace {
            view: PlatformView::SegmentedControl(Arc::clone(content)),
            takes_presses: true,
        })
    }

    fn platform_view_over<P: 'static>(
        mut self,
        shown: impl Property<Option<P>>,
        in_place: fn(&P) -> PlatformViewInPlace,
    ) -> Self {
        self.keep_animated(&shown);
        self.laid_in_place = Some(derived_for_kit("platform view", move || {
            shown.read_with(|shown| shown.as_ref().map(in_place))
        }));
        self
    }
}
