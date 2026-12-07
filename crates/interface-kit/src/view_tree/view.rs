use std::rc::Rc;

use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Insets, Point, Rect};
use host_contract::{Haptic, HitKind, KeyEvent};
use reactive_values::{Derived, ScopeId, ScopeOwner, current_scope_id, derived_for_kit, scope};

use crate::describing::{ControlId, ControlStates, Role};
use crate::theme::Theme;
use crate::view_tree::keyed::KeyedParts;
use crate::view_tree::layer::{GroupNumbers, LayerKind};
use crate::view_tree::leaf::{CutTextLeaf, DrawContext, Leaf, TextLeaf, TextLook};
use crate::view_tree::list::{ListParts, RowsParts};
use crate::view_tree::property::Property;
use crate::view_tree::scrolled::ScrollerParts;
use crate::view_tree::sent::Sent;
use crate::view_tree::style::{Alignment, Style};
use crate::view_tree::wrapped::WrappedControl;

mod describing_views;
mod motion_views;
mod paste_control_views;

pub use motion_views::{Drag, ViewMotion, animation, animation_with};
pub use paste_control_views::paste_control_place;

/// Whether a view cuts what the views inside it show to its own rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clipping {
    /// The views inside it show wherever they lie.
    Free,
    /// They show, are described and are taken only inside its rectangle.
    ToOwnRect,
}

pub type Look = Box<dyn Fn(&DrawContext, &mut DisplayList)>;

/// What a view sends for a key that reaches it, if anything.
pub type OnKey<A> = Rc<dyn Fn(&KeyEvent) -> Option<Sent<A>>>;

/// Where a view's descriptions go: in the group it is described in, if not the nearest described view around it, and
/// whether before its siblings' or in tree order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DescribedPlace {
    pub group: Option<ControlId>,
    pub before_siblings: bool,
}

impl DescribedPlace {
    pub const IN_TREE: Self = Self {
        group: None,
        before_siblings: false,
    };
}

/// What a described view says it is: its role, and its label read when the kit describes it.
pub struct ViewDescription {
    pub role: Role,
    pub label: Box<dyn Fn() -> String>,
    pub value: Option<Box<dyn Fn() -> String>>,
    pub states: ControlStates,
    pub states_from: Option<Box<dyn Fn() -> ControlStates>>,
}

/// What a view that shows a component while a value is true keeps, to set the component up again later.
pub struct ShownWhen<A> {
    pub shown: Derived<bool>,
    pub set_up: Box<dyn Fn() -> View<A>>,
}

/// Which side of the selection a view draws on, where the host draws the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionSide {
    /// Under the selection, in the frame's display list.
    Under,
    /// Over the selection, in the frame's `over_selection`, with every view after it among the root's children.
    Over,
}

/// One part of the interface as a set-up returns it, before the kit mounts it into the view tree: its style, its
/// children, its drawing in its own coordinates, and what it does with input.
///
/// It is built by the kit's builders, such as [`column`], [`text`] and [`component`], and their properties.
pub struct View<A> {
    pub(crate) name: &'static str,
    pub(crate) named_by_builder: bool,
    pub(crate) style: Style,
    pub(crate) style_from: Option<Box<dyn Fn() -> Style>>,
    pub(crate) children: Vec<Self>,
    pub(crate) leaf: Option<Rc<dyn Leaf<A>>>,
    pub(crate) wrapped: Option<Box<dyn WrappedControl>>,
    pub(crate) selection_side: SelectionSide,
    pub(crate) looks: Vec<Look>,
    pub(crate) press: Option<Sent<A>>,
    pub(crate) haptic_on_press: Option<Haptic>,
    pub(crate) on_key: Option<OnKey<A>>,
    pub(crate) description: Option<ViewDescription>,
    pub(crate) hit_kind: Option<HitKind>,
    pub(crate) shown_when: Option<ShownWhen<A>>,
    pub(crate) overlay: Option<ShownWhen<A>>,
    pub(crate) layer: Option<LayerKind>,
    pub(crate) layer_while: Option<Derived<bool>>,
    pub(crate) motion: ViewMotion<A>,
    pub(crate) group_numbers: Option<Box<dyn Fn() -> GroupNumbers>>,
    pub(crate) scroller: Option<ScrollerParts>,
    pub(crate) list: Option<ListParts<A>>,
    pub(crate) rows: Option<RowsParts<A>>,
    pub(crate) keyed: Option<KeyedParts<A>>,
    pub(crate) shown_while_row_hovered: bool,
    pub(crate) focused_at_start: bool,
    pub(crate) clipping: Clipping,
    pub(crate) described_place: DescribedPlace,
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
            style_from: None,
            children,
            leaf: None,
            wrapped: None,
            selection_side: SelectionSide::Under,
            looks: Vec::new(),
            press: None,
            haptic_on_press: None,
            on_key: None,
            description: None,
            hit_kind: None,
            shown_when: None,
            overlay: None,
            layer: None,
            layer_while: None,
            motion: ViewMotion::still(),
            group_numbers: None,
            scroller: None,
            list: None,
            rows: None,
            keyed: None,
            shown_while_row_hovered: false,
            focused_at_start: false,
            clipping: Clipping::Free,
            described_place: DescribedPlace::IN_TREE,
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

    /// The view drawn, with every view after it among the root's children, into the frame's `over_selection` on a host
    /// that draws the selection, over the platform's selection views. It marks one of the root's children, while the
    /// platform's views are not yet slots in the display list.
    #[must_use]
    pub const fn draws_over_selection(mut self) -> Self {
        self.selection_side = SelectionSide::Over;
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

    /// The view laid out with the style a plain function gives of a property's value, in place of [`Self::style`]'s,
    /// and laid out again when the value changes, as a view placed or sized by the app's model is.
    #[must_use]
    pub fn style_from<T: 'static>(
        mut self,
        source: impl Property<T>,
        style: fn(&T) -> Style,
    ) -> Self {
        self.keep_animated(&source);
        self.style_from = Some(Box::new(move || source.read_with(style)));
        self
    }

    /// The view sending `action` when pressed, unless a view over it takes the press first.
    #[must_use]
    pub fn on_press(mut self, action: A) -> Self {
        self.press = Some(Sent::Action(action));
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
    pub fn on_key(mut self, on_key: fn(&KeyEvent) -> Option<A>) -> Self
    where
        A: 'static,
    {
        self.on_key = Some(Rc::new(move |key| on_key(key).map(Sent::Action)));
        self
    }

    /// The view having the keyboard's focus when the app starts: the view itself if it is described, or the first
    /// control its leaf describes.
    #[must_use]
    pub const fn focused_at_start(mut self) -> Self {
        self.focused_at_start = true;
        self
    }

    /// The view cutting what the views inside it show, are described at and take to its own rectangle, as a scroll view
    /// does.
    #[must_use]
    pub const fn clips(mut self) -> Self {
        self.clipping = Clipping::ToOwnRect;
        self
    }

    /// The view opening the component `set_up`, as [`component`] sets it up, while a property's value is true: an
    /// overlay, such as a menu, a dialog or a calendar.
    ///
    /// The component is set up in a scope inside the one this view was built in, the opener's, so it reads the
    /// opener's handles, and it goes with the opener's scope. The kit lays it out over the whole app area, on top of
    /// everything, as a [`LayerKind::Overlay`] layer, and offers it every event first. When the value turns false each
    /// of its leaves is told to [`Leaf::close`], and it is dropped once it is still; when the opener goes it is dropped
    /// at once. A view opens one overlay.
    #[must_use]
    pub fn overlay<P: Copy + 'static>(
        mut self,
        shown: impl Property<bool>,
        name: &'static str,
        props: P,
        set_up: fn(P) -> View<A>,
    ) -> Self
    where
        A: 'static,
    {
        assert!(self.overlay.is_none(), "a view opens one overlay");
        self.overlay = Some(ShownWhen {
            shown: derived_for_kit("overlay shown", move || shown.read_with(|shown| *shown)),
            set_up: Box::new(move || component(name, props, set_up)),
        });
        self
    }

    /// What the host is told lies under a point of the view, unless a view over it says otherwise. A view that shows
    /// only [`HitKind::Background`] lets the pointer through, it and the views under it, to a wrapped control under the
    /// views.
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

/// One line of words that shows a property's text cut to the width its parent gives it, ending in an ellipsis where it
/// is cut. It takes the room left along a row and the whole width of a column.
#[must_use]
pub fn cut_text<A>(look: TextLook, shown: impl Property<String>) -> View<A> {
    let mut view = leaf("cut text", CutTextLeaf::new(look, shown)).style(Style {
        grow: 1.0,
        shrink: 1.0,
        ..Style::COLUMN
    });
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
