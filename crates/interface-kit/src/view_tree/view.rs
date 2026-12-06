use std::rc::Rc;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect};
use host_contract::{Haptic, HitKind, KeyEvent};
use reactive_values::{Derived, ScopeId, ScopeOwner, current_scope_id, derived_for_kit, scope};

use crate::animation::{Animated, DragAxis, DragRelease, Glide, Motion};
use crate::describing::{ControlState, ControlStates, Role};
use crate::theme::Theme;
use crate::view_tree::layer::{GroupNumbers, LayerKind};
use crate::view_tree::leaf::{DrawContext, Leaf, TextLeaf, TextLook};
use crate::view_tree::list::{ListParts, RowsParts};
use crate::view_tree::property::Property;
use crate::view_tree::scrolled::ScrollerParts;
use crate::view_tree::style::{Alignment, Style};
use crate::view_tree::wrapped::WrappedControl;

pub type Look = Box<dyn Fn(&DrawContext, &mut DisplayList)>;

/// What a described view says it is: its role, and its label read when the kit describes it.
pub struct ViewDescription {
    pub role: Role,
    pub label: Box<dyn Fn() -> String>,
    pub value: Option<Box<dyn Fn() -> String>>,
    pub states: ControlStates,
}

/// What a view that is a handle for a drag keeps: the value it holds, along which line, and the action its release
/// sends.
pub struct Drag<A> {
    pub value: Animated,
    pub axis: DragAxis,
    pub release: fn(DragRelease) -> A,
}

/// What a view keeps of what moves it: the animated values it reads, whose moving asks for frames, the drag it is a
/// handle for, and its glide.
pub struct ViewMotion<A> {
    pub kept_animated: Vec<Animated>,
    pub drag: Option<Drag<A>>,
    pub glide: Option<Glide>,
}

/// What a view that shows a component while a value is true keeps, to set the component up again later.
pub struct ShownWhen<A> {
    pub shown: Derived<bool>,
    pub set_up: Box<dyn Fn() -> View<A>>,
}

/// One part of the interface as a set-up returns it, before the kit mounts it into the view tree: its style, its
/// children, its drawing in its own coordinates, and what it does with input.
///
/// It is built by the kit's builders, such as [`column`], [`text`] and [`component`], and their properties.
pub struct View<A> {
    pub(crate) name: &'static str,
    pub(crate) named_by_builder: bool,
    pub(crate) style: Style,
    pub(crate) children: Vec<Self>,
    pub(crate) leaf: Option<Rc<dyn Leaf<A>>>,
    pub(crate) wrapped: Option<Box<dyn WrappedControl>>,
    pub(crate) looks: Vec<Look>,
    pub(crate) press: Option<A>,
    pub(crate) haptic_on_press: Option<Haptic>,
    pub(crate) on_key: Option<fn(&KeyEvent) -> Option<A>>,
    pub(crate) description: Option<ViewDescription>,
    pub(crate) hit_kind: Option<HitKind>,
    pub(crate) shown_when: Option<ShownWhen<A>>,
    pub(crate) layer: Option<LayerKind>,
    pub(crate) layer_while: Option<Derived<bool>>,
    pub(crate) motion: ViewMotion<A>,
    pub(crate) group_numbers: Option<Box<dyn Fn() -> GroupNumbers>>,
    pub(crate) scroller: Option<ScrollerParts>,
    pub(crate) list: Option<ListParts<A>>,
    pub(crate) rows: Option<RowsParts<A>>,
    pub(crate) shown_while_row_hovered: bool,
    pub(crate) focused_at_start: bool,
    pub(crate) scope: ScopeId,
    pub(crate) scope_owners: Vec<ScopeOwner>,
}

impl<A> std::fmt::Debug for View<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("View")
            .field("name", &self.name)
            .field("style", &self.style)
            .field("children", &self.children)
            .finish_non_exhaustive()
    }
}

impl<A> View<A> {
    pub(crate) fn new(name: &'static str, style: Style, children: Vec<Self>) -> Self {
        Self {
            name,
            named_by_builder: true,
            style,
            children,
            leaf: None,
            wrapped: None,
            looks: Vec::new(),
            press: None,
            haptic_on_press: None,
            on_key: None,
            description: None,
            hit_kind: None,
            shown_when: None,
            layer: None,
            layer_while: None,
            motion: ViewMotion {
                kept_animated: Vec::new(),
                drag: None,
                glide: None,
            },
            group_numbers: None,
            scroller: None,
            list: None,
            rows: None,
            shown_while_row_hovered: false,
            focused_at_start: false,
            scope: current_scope_id(),
            scope_owners: Vec::new(),
        }
    }

    /// The view named `name`, which a script and a failing check name it by, in place of its builder's name.
    #[must_use]
    pub const fn named(mut self, name: &'static str) -> Self {
        self.name = name;
        self.named_by_builder = false;
        self
    }

    /// The view laid out by `style`.
    #[must_use]
    pub const fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// The view drawn by `draw`, which reads nothing but what the context gives it.
    #[must_use]
    pub fn draw(mut self, draw: fn(&DrawContext, &mut DisplayList)) -> Self {
        self.looks.push(Box::new(draw));
        self
    }

    /// The view drawn by a plain function of a property's value.
    #[must_use]
    pub fn draw_from<T: 'static>(
        mut self,
        source: impl Property<T>,
        draw: fn(&T, &DrawContext, &mut DisplayList),
    ) -> Self {
        self.keep_animated(&source);
        self.looks.push(Box::new(move |context, display_list| {
            source.read_with(|value| draw(value, context, display_list));
        }));
        self
    }

    /// The view filled whole with the colour a plain function gives of a property's value, or not at all for `None`.
    #[must_use]
    pub fn fill_from<T: 'static>(
        mut self,
        source: impl Property<T>,
        fill: fn(&T, &DrawContext) -> Option<Colour>,
    ) -> Self {
        self.keep_animated(&source);
        self.looks.push(Box::new(move |context, display_list| {
            if let Some(colour) = source.read_with(|value| fill(value, context)) {
                display_list.push(DisplayItem::FillRect {
                    rect: Rect::new(Point::new(0.0, 0.0), context.size()),
                    colour,
                });
            }
        }));
        self
    }

    /// The view declared a layer of `kind`: its group becomes a layer group, with a key from its place in the tree and
    /// a content number that changes only when what its views draw changes. Every layer is declared here. The kit's
    /// app declares its root view a [`LayerKind::Root`] layer, in place of any kind the root declared. Panics on a view
    /// that also glides or is an animation view, whose layer comes and goes with its motion.
    #[must_use]
    pub const fn layer(self, kind: LayerKind) -> Self {
        self.declare_layer(kind, None)
    }

    const fn declare_layer(mut self, kind: LayerKind, layer_while: Option<Derived<bool>>) -> Self {
        assert!(
            self.layer_while.is_none() && (layer_while.is_none() || self.layer.is_none()),
            "a view declares one layer, and one that comes and goes with its motion declares no other"
        );
        self.layer = Some(kind);
        self.layer_while = layer_while;
        self
    }

    fn keep_animated<T>(&mut self, source: &impl Property<T>) {
        if let Some(value) = source.animated_value() {
            self.motion.kept_animated.push(value);
        }
    }

    /// The view a handle for a drag along `axis`: a press of the pointer on it holds `value` where it shows, each move
    /// while the pointer is down sets the value to where it was held plus how far the pointer moved along the axis, and
    /// the release sends the action `release` gives of where it let the value go and how fast the pointer moved, for
    /// the app to set the value's goal, toward which it carries on at that speed.
    #[must_use]
    pub fn drag(mut self, value: Animated, axis: DragAxis, release: fn(DragRelease) -> A) -> Self {
        self.motion.kept_animated.push(value);
        self.motion.drag = Some(Drag {
            value,
            axis,
            release,
        });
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

    /// The view's group moved, scaled, turned and faded by the numbers a plain function gives of a property's value,
    /// worked out apart from its drawing: a change moves the group and draws nothing again.
    #[must_use]
    pub fn group_numbers_from<T: 'static>(
        mut self,
        source: impl Property<T>,
        numbers: fn(&T) -> GroupNumbers,
    ) -> Self {
        self.keep_animated(&source);
        self.group_numbers = Some(Box::new(move || source.read_with(numbers)));
        self
    }

    /// The view sending `action` when pressed, unless a view over it takes the press first.
    #[must_use]
    pub fn on_press(mut self, action: A) -> Self {
        self.press = Some(action);
        self
    }

    /// The view asking the host to play `haptic` when its press sends its action, by the pointer or by Return or
    /// Space while it has the keyboard's focus, on a host that plays haptics.
    #[must_use]
    pub const fn haptic_on_press(mut self, haptic: Haptic) -> Self {
        self.haptic_on_press = Some(haptic);
        self
    }

    /// The view sending the action a plain function gives of a key that reaches it: a key sent to it while it has the
    /// keyboard's focus, or one that the focused view inside it and the views between did not take.
    #[must_use]
    pub const fn on_key(mut self, on_key: fn(&KeyEvent) -> Option<A>) -> Self {
        self.on_key = Some(on_key);
        self
    }

    /// The view described as a `role` labelled by a property's text, with the id of its name and part 0; a view
    /// described as a focus stop's role, such as a button, is one of the stops the keyboard's focus moves among.
    #[must_use]
    pub fn describe(mut self, role: Role, label: impl Property<String>) -> Self {
        self.description = Some(ViewDescription {
            role,
            label: Box::new(move || label.read_with(Clone::clone)),
            value: None,
            states: ControlStates::NONE,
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

    /// The view having the keyboard's focus when the app starts: the view itself if it is described, or the first
    /// control its leaf describes.
    #[must_use]
    pub const fn focused_at_start(mut self) -> Self {
        self.focused_at_start = true;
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

    /// What the host is told lies under a point of the view, unless a view over it says otherwise.
    #[must_use]
    pub const fn hit_kind(mut self, kind: HitKind) -> Self {
        self.hit_kind = Some(kind);
        self
    }
}

/// The children of a column or a row: a tuple of views, a list of them, or none, `()`.
pub trait Children<A> {
    /// The views, in order.
    fn into_views(self) -> Vec<View<A>>;
}

impl<A> Children<A> for Vec<View<A>> {
    fn into_views(self) -> Self {
        self
    }
}

impl<A> Children<A> for () {
    fn into_views(self) -> Vec<View<A>> {
        Vec::new()
    }
}

macro_rules! children_of_tuples {
    ($(($($view:ident),+)),+) => {
        $(
            impl<A> Children<A> for ($(children_of_tuples!(@view $view, A),)+) {
                fn into_views(self) -> Vec<View<A>> {
                    let ($($view,)+) = self;
                    vec![$($view),+]
                }
            }
        )+
    };
    (@view $view:ident, $a:ident) => { View<$a> };
}

children_of_tuples!(
    (first),
    (first, second),
    (first, second, third),
    (first, second, third, fourth),
    (first, second, third, fourth, fifth),
    (first, second, third, fourth, fifth, sixth)
);

/// A view that lays its children out one below another.
#[must_use]
pub fn column<A>(children: impl Children<A>) -> View<A> {
    View::new("column", Style::COLUMN, children.into_views())
}

/// A view that lays its children out side by side.
#[must_use]
pub fn row<A>(children: impl Children<A>) -> View<A> {
    View::new("row", Style::ROW, children.into_views())
}

/// A view of a leaf, named `name`, which measures and draws itself.
#[must_use]
pub fn leaf<A>(name: &'static str, leaf: impl Leaf<A>) -> View<A> {
    let mut view = View::new(name, Style::COLUMN, Vec::new());
    view.leaf = Some(Rc::new(leaf));
    view
}

/// One line of words that shows a property's text, measured by the text's layout.
#[must_use]
pub fn text<A>(look: TextLook, shown: impl Property<String>) -> View<A> {
    let mut view = leaf("text", TextLeaf::new(look, shown));
    view.named_by_builder = true;
    view
}

fn draw_button(context: &DrawContext, display_list: &mut DisplayList) {
    let colour = if context.hovered() {
        Theme::LIGHT.hovered_fill
    } else {
        Theme::LIGHT.row_fill
    };
    display_list.push(DisplayItem::FillRoundedRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        corner_radius: f32::from(Theme::LIGHT.sizes.view_button_corner_radius),
        colour,
    });
}

/// A button showing a property's label, filled more darkly while the pointer is over it. It sends its action with
/// [`View::on_press`].
#[must_use]
pub fn button<A>(label: impl Property<String>) -> View<A> {
    View::new(
        "button",
        Style {
            padding: Insets::new(
                f32::from(Theme::LIGHT.sizes.view_button_padding_vertical),
                f32::from(Theme::LIGHT.sizes.view_button_padding_horizontal),
                f32::from(Theme::LIGHT.sizes.view_button_padding_vertical),
                f32::from(Theme::LIGHT.sizes.view_button_padding_horizontal),
            ),
            align_children: Alignment::Centre,
            justify_children: Alignment::Centre,
            ..Style::ROW
        },
        vec![text(TextLook::LABEL, label)],
    )
    .draw(draw_button)
    .hit_kind(HitKind::Control)
}

/// A component: the plain function `set_up`, given `props`, set up once in a scope of its own named `name`, which is
/// dropped with the view it returns. The view is named `name` unless the set-up named it.
#[must_use]
pub fn component<A, P: Copy + 'static>(
    name: &'static str,
    props: P,
    set_up: fn(P) -> View<A>,
) -> View<A> {
    let (mut view, owner) = scope(name, || set_up(props));
    if view.named_by_builder {
        view.name = name;
        view.named_by_builder = false;
    }
    view.scope_owners.push(owner);
    view
}

/// A view that holds the component `set_up`, as [`component`] sets it up, while a property's value is true.
///
/// The component is set up when the value becomes true, in a scope inside the one this view was built in, and dropped
/// with its scope when the value becomes false.
#[must_use]
pub fn shown_when<A: 'static, P: Copy + 'static>(
    shown: impl Property<bool>,
    name: &'static str,
    props: P,
    set_up: fn(P) -> View<A>,
) -> View<A> {
    let mut view = View::new("shown when", Style::COLUMN, Vec::new());
    view.shown_when = Some(ShownWhen {
        shown: derived_for_kit("shown when", move || shown.read_with(|shown| *shown)),
        set_up: Box::new(move || component(name, props, set_up)),
    });
    view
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

/// A view that holds one of today's controls while the interface moves onto the tree, and fills the room its parent
/// gives it.
#[must_use]
pub fn wrapped<A>(name: &'static str, control: impl WrappedControl) -> View<A> {
    let mut view = View::new(
        name,
        Style {
            grow: 1.0,
            ..Style::COLUMN
        },
        Vec::new(),
    );
    view.named_by_builder = false;
    view.wrapped = Some(Box::new(control));
    view
}
