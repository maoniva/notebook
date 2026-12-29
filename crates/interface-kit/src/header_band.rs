use geometry::Point;
use host_contract::HitKind;
use reactive_values::Derived;

use crate::{Length, Placing, Style, View, column};

/// The band at the top of a sidebar that lies beside the middle part, as tall as `height`, over what scrolls in the
/// sidebar and under the buttons there. It draws nothing.
///
/// It takes every press on it and sends nothing, so that none reaches what scrolls under it, and tells the host that
/// only paper lies there, for the window to be moved by.
#[must_use]
pub fn header_band<A: Clone + 'static>(height: Derived<u16>) -> View<A> {
    column(())
        .named("header band")
        .style_from(height, |height| across_the_top(*height))
        .hit_kind(HitKind::Control)
        .bare_paper()
        .takes_presses_and_sends_nothing()
}

fn across_the_top(height: u16) -> Style {
    Style {
        width: Length::Fill,
        height: Length::Fixed(f32::from(height)),
        placing: Placing::At(Point::new(0.0, 0.0)),
        ..Style::COLUMN
    }
}
