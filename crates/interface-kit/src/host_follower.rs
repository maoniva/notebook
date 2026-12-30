use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::HostState;

use crate::view_tree::{DrawContext, Leaf, Length, Placing, Style, View, leaf};

struct HostFollower<F> {
    follow: F,
}

impl<A, F: Fn(&HostState) + 'static> Leaf<A> for HostFollower<F> {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn follow_host(&self, state: &HostState) {
        (self.follow)(state);
    }
}

/// A view that takes no room and draws nothing, and hands `follow` the host's state whenever the host tells it.
pub fn host_follower<A>(name: &'static str, follow: impl Fn(&HostState) + 'static) -> View<A> {
    leaf(name, HostFollower { follow }).style(Style {
        placing: Placing::At(Point::new(0.0, 0.0)),
        width: Length::Fixed(0.0),
        height: Length::Fixed(0.0),
        ..Style::COLUMN
    })
}
