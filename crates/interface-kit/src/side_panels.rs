use geometry::{Point, Rect, Vector};
use host_contract::{HostRequest, HostTime, ScrollEvent};
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use crate::Theme;
use crate::view_tree::{GroupNumbers, LayerKind, Length, Placing, Style, View, column};

mod buttons;
mod column;
mod edge_drag;
mod places;
mod state;
mod swipe;

pub use buttons::{SidebarButtonDrawing, sidebar_button_place};
pub use places::{
    OpenSidebars, SidePanelsEdgePointer, SidePanelsRoom, SidePanelsSizes, SidePanelsStart,
    SidePanelsSwipe, SidebarPlace, SidebarPlaces, SidebarSide, SidebarWidthRange, SidebarWidths,
};
use state::PanelsState;

/// Where the side panels and the middle part between them lie, and what moves them.
///
/// It holds how wide and how far open each sidebar is, the spring each opens and closes on, the drag of an edge, a
/// swipe, and what is asked of the host's window. Its user makes it in a set-up with [`side_panels_place`] and hands
/// it to the [`side_panels`] view; it starts it with [`SidePanelsPlace::start`], tells it the room, the time and
/// which sidebars are open, and reads where each part lies. It keeps the middle part's place, because a sidebar moves
/// the middle part only as far as it must: the middle part slides clear of an opening sidebar while the area has room
/// for both, and when it has none it asks the host to widen the window, on the sidebar's own side where it can, so
/// that what the middle part shows stays where it is on the screen. Whatever room has not come when the sidebar's
/// spring settles, the middle part takes by narrowing. On a host that cannot widen its window it narrows at once as
/// the sidebar starts to open. A closing sidebar moves nothing. The middle part's width changes only then and when
/// the area is resized, never frame by frame as a sidebar moves.
///
/// Dragging an open sidebar's inner edge, which the view takes itself, sets its width, within its range, pushing the
/// middle part aside; when the middle part has nowhere left to go it asks for the room on the far side from the
/// sidebar, so the pointer and the edge stay together, and where none can come the middle part narrows down to its
/// least width.
///
/// A sideways swipe of the fingers on a trackpad that no scroll view took moves a sidebar with the fingers and lets
/// it settle as they lift, and a wheel's sideways clicks open or close one in a step
/// ([`SidePanelsPlace::take_swipe`]).
///
/// It asks the host for the window's least size: the middle part's least width with each open sidebar's, and the
/// least height.
#[derive(Clone, Copy, Debug)]
pub struct SidePanelsPlace {
    sizes: SidePanelsSizes,
    state: Reactive<PanelsState>,
}

/// Everything a [`SidePanelsPlace`] held at a moment, to be put back with [`SidePanelsPlace::put_back`].
#[derive(Clone, Debug)]
pub struct SidePanelsMoment(PanelsState);

/// Makes the place of side panels kept to `sizes`, in the current scope: in no room, with both closed and still.
#[track_caller]
#[must_use]
pub fn side_panels_place(sizes: SidePanelsSizes) -> SidePanelsPlace {
    SidePanelsPlace {
        sizes,
        state: Reactive::new_for_kit("side panels", PanelsState::closed(sizes)),
    }
}

impl SidePanelsPlace {
    /// Starts the panels as `start` says, still.
    pub fn start(self, start: &SidePanelsStart, time: HostTime) {
        self.state
            .set(PanelsState::started(self.sizes, start, time));
    }

    /// The room, sent again whenever any of it changes. A widening that follows a request for room is taken as
    /// that room; any other change of width places the middle part afresh. The response says whether the room set a
    /// sidebar's width, as it does when it arrives for an edge being dragged.
    #[must_use]
    pub fn lay_out(self, room: SidePanelsRoom, time: HostTime) -> bool {
        self.change(|state| {
            let widths = state.widths;
            state.lay_out(room, time);
            state.widths != widths
        })
    }

    /// Gives the middle part `middle_widest` as its widest from now on. When that differs from what it was, the middle
    /// part is placed afresh, as a change of the area's width places it.
    pub fn set_middle_widest(self, middle_widest: f32) {
        self.change(|state| state.set_middle_widest(middle_widest));
    }

    /// Draws the panels' buttons in `theme` from now on, as when the platform's appearance changes.
    pub fn set_theme(self, theme: Theme) {
        self.change(|state| state.theme = theme);
    }

    /// Follows which sidebars are open: each that changed heads for its goal on the spring, or goes there at once
    /// with less motion, and an opening one asks for room.
    pub fn set_open(self, open: OpenSidebars, time: HostTime) {
        self.change(|state| state.set_open(open, time));
    }

    /// Moves what moves with time on to `time`: each sidebar's progress on its spring, and the middle part pushed by
    /// it. The time is kept only while a spring moves, so panels that lie still are not worked out again.
    pub fn advance(self, time: HostTime) {
        self.change(|state| state.advance(time));
    }

    /// Takes a sideways swipe that no scroll view took: the fingers on a trackpad moving a sidebar with them and
    /// letting it settle as they lift, or a wheel's clicks opening or closing one in a step. A line of a wheel is
    /// `line_length` pixels.
    ///
    /// A swipe is claimed once its travel passes 8, when it is more sideways than up and down by 1.2 times. If its
    /// travel would close a sidebar that shows, it moves only that sidebar; otherwise travel to the right opens the
    /// left sidebar and to the left the right one, and travel back closes the one it opened and opens the other. As
    /// the fingers lift each sidebar part way goes the way its last move went, when that was more than 3, and
    /// otherwise to the nearer end, and the response says which are then open, for the user to apply with
    /// [`Self::set_open`]. A wheel's sideways clicks within 300 ms of one another step once at 70, and then wait for
    /// 300 ms of quiet.
    #[must_use]
    pub fn take_swipe(
        self,
        scroll: &ScrollEvent,
        line_length: f32,
        time: HostTime,
    ) -> SidePanelsSwipe {
        self.change(|state| state.take_swipe(scroll, line_length, time))
    }

    /// Adds what is asked of the host since the last call: a frame while the panels move, and the window's least size
    /// and growth.
    pub fn drain_requests(self, requests: &mut Vec<HostRequest>) {
        self.change(|state| state.drain_requests(requests));
    }

    /// Everything held now, for a user that moves the panels and then puts them back.
    #[must_use]
    pub fn moment(self) -> SidePanelsMoment {
        SidePanelsMoment(self.state.get_untracked_for_kit())
    }

    /// Puts the panels back as they were at `moment`.
    pub fn put_back(self, moment: SidePanelsMoment) {
        self.state.set(moment.0);
    }

    /// Whether the fingers on a trackpad are moving a sidebar now.
    #[must_use]
    pub fn is_swiped(self) -> bool {
        self.state.with(PanelsState::is_swiped)
    }

    /// Where each part lies now.
    #[must_use]
    pub fn places(self) -> SidebarPlaces {
        self.state.with(PanelsState::places)
    }

    /// The widths the person set, for saving.
    #[must_use]
    pub fn widths(self) -> SidebarWidths {
        self.state.with(|state| state.widths)
    }

    /// Whether `side`'s inner edge lies under `point` while the edge drags.
    #[must_use]
    pub fn edge_holds(self, side: SidebarSide, point: Point) -> bool {
        self.state.with(|state| state.edge_holds(side, point))
    }

    /// Where the button of `side` lies: at the top of the area, inset from its edge, and, where the platform draws the
    /// window's own buttons over the area, level with them, the left one beside them and the right one as far from the
    /// right edge as they are from the left. It does not move with the sidebar.
    #[must_use]
    pub fn button_place(self, side: SidebarSide) -> Rect {
        self.state.with(|state| state.button_place(side))
    }

    /// Where paper lies behind the button of `side` once its sidebar is open in full, in the sidebar's coordinates:
    /// where the button does, and behind the window's own buttons beside it where the platform draws them over the
    /// area.
    #[must_use]
    pub fn paper_behind_button(self, side: SidebarSide) -> Rect {
        self.state.with(|state| state.paper_behind_button(side))
    }

    /// The button of `side` as its view draws it: where it lies, its picture and the theme.
    #[must_use]
    pub fn button_drawing(self, side: SidebarSide) -> SidebarButtonDrawing {
        self.state.with(|state| state.button_drawing(side))
    }

    fn change<R>(self, change: impl FnOnce(&mut PanelsState) -> R) -> R {
        let mut state = self.state.get_untracked_for_kit();
        let result = change(&mut state);
        self.state.set(state);
        result
    }

    fn part(self, name: &'static str, rect_of: fn(&PanelsState) -> Rect) -> Derived<Rect> {
        derived_for_kit(name, move || self.state.with(rect_of))
    }
}

const fn laid_out_at_its_size(content: Rect) -> Style {
    Style {
        width: Length::Fixed(content.size.width),
        height: Length::Fixed(content.size.height),
        placing: Placing::At(Point::new(0.0, 0.0)),
        ..Style::COLUMN
    }
}

const fn moved_to(content: Rect) -> GroupNumbers {
    GroupNumbers {
        offset: Vector::new(content.origin.x, content.origin.y),
        ..GroupNumbers::NONE
    }
}

fn part_view<A: 'static>(name: &'static str, place: Derived<Rect>, view: View<A>) -> View<A> {
    column((view,))
        .named(name)
        .style_from(place, |place| laid_out_at_its_size(*place))
        .group_numbers_from(place, |place| moved_to(*place))
        .layer(LayerKind::Pane)
}

fn edge_view<A: 'static>(
    place: SidePanelsPlace,
    side: SidebarSide,
    on_edge: fn(SidePanelsEdgePointer) -> A,
) -> View<A> {
    let (name, edge) = match side {
        SidebarSide::Left => (
            "left panel edge",
            place.part("left panel edge place", |state| {
                state.edge_place(SidebarSide::Left)
            }),
        ),
        SidebarSide::Right => (
            "right panel edge",
            place.part("right panel edge place", |state| {
                state.edge_place(SidebarSide::Right)
            }),
        ),
    };
    column(())
        .named(name)
        .style_from(edge, |edge| Style {
            width: Length::Fixed(edge.size.width),
            height: Length::Fixed(edge.size.height),
            placing: Placing::At(edge.origin),
            ..Style::COLUMN
        })
        .on_pointer_answered(move |pointer, time| {
            on_edge(place.change(|state| state.drag_edge(side, pointer, time)))
        })
}

/// The side panels view: a middle part between a left and a right panel that slide open and shut beside it, each
/// holding its view, a component of the app's, where `place` says it lies.
///
/// Each part is laid out at its size from the view's corner and moved to where it lies by its group's offset, in a
/// layer of the kind [`LayerKind::Pane`], so that a panel sliding open or shut, or the middle part moving clear of one,
/// draws nothing again but what newly shows. The view knows nothing of what its parts hold.
///
/// Over the parts lies a view of each panel's inner edge, as wide as the theme's handle and the whole height: it
/// follows the mouse, drags the panel's width by a primary press of a mouse or a pen, and sends `on_edge` of each
/// pointer event it was given, in the order the app's other news is applied. While its panel is not open far enough
/// for the edge to drag it lies at the same size just left of the area, where no press lands, so that it keeps its
/// size and draws nothing again as the panel opens and closes.
#[must_use]
pub fn side_panels<A: 'static>(
    place: SidePanelsPlace,
    left: View<A>,
    middle: View<A>,
    right: View<A>,
    on_edge: fn(SidePanelsEdgePointer) -> A,
) -> View<A> {
    let left_place = place.part("left panel place", |state| {
        state.place_of(SidebarSide::Left).content
    });
    let middle_place = place.part("middle part place", PanelsState::middle);
    let right_place = place.part("right panel place", |state| {
        state.place_of(SidebarSide::Right).content
    });
    column((
        part_view("left panel", left_place, left),
        part_view("middle part", middle_place, middle),
        part_view("right panel", right_place, right),
        edge_view(place, SidebarSide::Left, on_edge),
        edge_view(place, SidebarSide::Right, on_edge),
    ))
    .named("side panels")
    .style(Style::WHOLE_AREA)
}
