use std::rc::Rc;

use reactive_values::derived_for_kit;

use crate::animation::{Animated, DragAxis, DragRelease, Glide, Motion};
use crate::view_tree::layer::{GroupNumbers, LayerKind};
use crate::view_tree::property::Property;
use crate::view_tree::sent::Sent;
use crate::view_tree::style::Style;
use crate::view_tree::view::View;

/// When a press on a handle for a drag begins to hold the drag's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragStart {
    /// As it goes down.
    OnPress,
    /// Once the pointer has moved [`crate::FINGER_DRAG_DISTANCE`], more along the drag's axis than across it. Until
    /// then the press is the one of the views under the pointer.
    OnceMoved,
}

/// What a view that is a handle for a drag keeps: the value it holds, along which line, when a press begins to hold
/// it, the least place it takes the value to, and the action its release sends, if any.
pub struct Drag<A> {
    pub value: Animated,
    pub axis: DragAxis,
    pub start: DragStart,
    pub least_place: f64,
    pub release: Rc<dyn Fn(DragRelease) -> Option<Sent<A>>>,
}

/// What a view keeps of what moves it: the animated values it reads, whose moving asks for frames, the drag it is a
/// handle for, and its glide.
pub struct ViewMotion<A> {
    pub kept_animated: Vec<Animated>,
    pub drag: Option<Drag<A>>,
    pub glide: Option<Glide>,
}

impl<A> ViewMotion<A> {
    /// The motion of a view that nothing moves.
    pub const fn still() -> Self {
        Self {
            kept_animated: Vec::new(),
            drag: None,
            glide: None,
        }
    }
}

impl<A: 'static> View<A> {
    /// The view a handle for a drag along `axis`: a press of the pointer on it holds `value` where it shows, each move
    /// while the pointer is down sets the value to where it was held plus how far the pointer moved along the axis, and
    /// the release sends the action `release` gives of where it let the value go and how fast the pointer moved, for
    /// the app to set the value's goal, toward which it carries on at that speed.
    #[must_use]
    pub fn drag(self, value: Animated, axis: DragAxis, release: fn(DragRelease) -> A) -> Self {
        self.handle_for(Drag {
            value,
            axis,
            start: DragStart::OnPress,
            least_place: f64::NEG_INFINITY,
            release: Rc::new(move |drag_release| Some(Sent::Action(release(drag_release)))),
        })
    }

    #[must_use]
    pub(crate) fn drag_once_moved(
        self,
        value: Animated,
        axis: DragAxis,
        least_place: f64,
        release: impl Fn(DragRelease) -> Option<A> + 'static,
    ) -> Self {
        self.handle_for(Drag {
            value,
            axis,
            start: DragStart::OnceMoved,
            least_place,
            release: Rc::new(move |drag_release| release(drag_release).map(Sent::Action)),
        })
    }

    fn handle_for(mut self, drag: Drag<A>) -> Self {
        self.motion.kept_animated.push(drag.value);
        self.motion.drag = Some(drag);
        self
    }

    /// The view gliding by `motion` to where layout puts it: when layout moves it, it is drawn where it was and its
    /// group's offset takes it to its new place, drawing nothing again, with a layer of the kind
    /// [`LayerKind::Animation`] declared while it glides. Panics on a view that declared a layer already, and the kit's
    /// app panics on a root view that glides, as it declares the root's layer.
    #[must_use]
    pub fn glides(mut self, motion: Motion) -> Self {
        let glide = Glide::new(motion);
        self.motion.kept_animated.extend(glide.values());
        self.motion.glide = Some(glide);
        self.declare_layer(
            LayerKind::Animation,
            Some(derived_for_kit("glide runs", move || glide.is_gliding())),
        )
    }
}

/// The animation view: a view around `content` that moves, scales, turns and fades it by an animated value.
///
/// Its group numbers are those a plain function gives of the value, and it declares a layer of the kind
/// [`LayerKind::Animation`] while the value is held or moving. It cannot be a kit app's root view, whose layer the kit
/// declares: the kit's app panics on one.
#[must_use]
pub fn animation<A>(
    value: Animated,
    numbers: fn(&f64) -> GroupNumbers,
    content: View<A>,
) -> View<A> {
    View::new("animation", Style::COLUMN, vec![content])
        .group_numbers_from(value, numbers)
        .declare_layer(
            LayerKind::Animation,
            Some(derived_for_kit("animation runs", move || {
                value.is_running()
            })),
        )
}

/// The animation view, as [`animation`] makes it, whose group numbers a plain function gives of the animated value and
/// a property's value, such as the point a bar grows from.
#[must_use]
pub fn animation_with<A, T: 'static>(
    value: Animated,
    with: impl Property<T>,
    numbers: fn(f64, &T) -> GroupNumbers,
    content: View<A>,
) -> View<A> {
    let mut view = View::new("animation", Style::COLUMN, vec![content]).declare_layer(
        LayerKind::Animation,
        Some(derived_for_kit("animation runs", move || {
            value.is_running()
        })),
    );
    view.motion.kept_animated.push(value);
    view.group_numbers = Some(Box::new(move || {
        let come = value.place();
        with.read_with(|with| numbers(come, with))
    }));
    view
}
