use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect};
use host_contract::HitKind;
use reactive_values::Derived;

use crate::{ControlSizes, Length, Placing, Style, View, column};

/// The band at the top of a sidebar that lies beside the middle part, over what scrolls in the sidebar and under the
/// buttons there, in the sidebar's coordinates.
///
/// It draws paper behind each button, so that the button reads over what lies under it, and nothing anywhere else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderBand {
    height: u16,
    corner_radius: u16,
    paper: Colour,
    paper_behind_buttons: [Option<Rect>; 2],
}

impl HeaderBand {
    /// A band sized by `sizes` that draws `paper`, which the sidebar is filled with, behind the button that opens the
    /// sidebar, and the window's own buttons beside it, at `paper_behind_sidebar_button`, and behind the
    /// button of the sidebar's own header at `paper_behind_header_button`, if it has one.
    #[must_use]
    pub const fn new(
        sizes: &ControlSizes,
        paper: Colour,
        paper_behind_sidebar_button: Rect,
        paper_behind_header_button: Option<Rect>,
    ) -> Self {
        Self {
            height: sizes.header_band_height,
            corner_radius: sizes.sidebar_button_corner_radius,
            paper,
            paper_behind_buttons: [
                Some(paper_behind_sidebar_button),
                paper_behind_header_button,
            ],
        }
    }

    fn draw(&self, display_list: &mut DisplayList) {
        for rect in self.paper_behind_buttons.into_iter().flatten() {
            display_list.push(DisplayItem::FillRoundedRect {
                rect,
                corner_radius: f32::from(self.corner_radius),
                colour: self.paper,
            });
        }
    }
}

/// The header band as a view, with no height while `band` gives none.
///
/// It takes every press on it and sends nothing, so that none reaches what scrolls under it, and tells the host that
/// only paper lies there, for the window to be moved by.
#[must_use]
pub fn header_band<A: Clone + 'static>(band: Derived<Option<HeaderBand>>) -> View<A> {
    column(())
        .named("header band")
        .style_from(band, |band| across_the_top(band.as_ref()))
        .draw_from(band, |band, _, display_list| {
            if let Some(band) = band {
                band.draw(display_list);
            }
        })
        .hit_kind(HitKind::Control)
        .bare_paper()
        .takes_presses_and_sends_nothing()
}

fn across_the_top(band: Option<&HeaderBand>) -> Style {
    Style {
        width: Length::Fill,
        height: Length::Fixed(band.map_or(0.0, |band| f32::from(band.height))),
        placing: Placing::At(Point::new(0.0, 0.0)),
        ..Style::COLUMN
    }
}
