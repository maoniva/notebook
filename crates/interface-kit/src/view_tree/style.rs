use geometry::{Insets, Point};
use taffy::prelude::{auto, length, percent};

/// How long a view asks to be along one axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    /// As long as its content: its children, or a leaf's measured size.
    Auto,
    /// Exactly this many pixels.
    Fixed(f32),
    /// As long as the view that holds it, less that view's padding.
    Fill,
}

/// The way a view lays its children out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// One below another, the first at the top.
    Column,
    /// Side by side, the first at the left.
    Row,
}

/// Where children sit along an axis of the view that holds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    /// At the start: the top or the left.
    Start,
    /// In the middle.
    Centre,
    /// At the end: the bottom or the right.
    End,
    /// Across the whole of it, for children whose length across is [`Length::Auto`]; at the start along it.
    Stretch,
}

/// Where a view goes among its parent's children.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placing {
    /// After the child before it, as its parent's direction lays them out.
    InTurn,
    /// At this point of its parent, taking no room from the other children.
    At(Point),
}

/// How a view asks to be laid out, in the kit's own type; the kit maps it onto Taffy's.
///
/// It offers few of Taffy's options (`docs/not-yet.md`): no grid and no aspect ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The way the view lays out its children.
    pub direction: Direction,
    /// How wide the view asks to be.
    pub width: Length,
    /// How tall the view asks to be.
    pub height: Length,
    /// The room kept clear inside the view's edges.
    pub padding: Insets,
    /// The room between one child and the next.
    pub gap: f32,
    /// How much of the room left over along its parent's direction the view takes, against its siblings.
    pub grow: f32,
    /// How much the view gives up when its parent has too little room, against its siblings.
    pub shrink: f32,
    /// Where the children sit across the view's direction.
    pub align_children: Alignment,
    /// Where the children sit along the view's direction, together.
    pub justify_children: Alignment,
    /// Where the view goes among its parent's children.
    pub placing: Placing,
    /// Whether a child that does not fit after the ones before it along the view's direction starts a new line below
    /// them, or to their right in a column, [`Style::gap`] away.
    pub wraps: bool,
    /// Whether the view may be shorter or narrower than its content when its parent has too little room, as a scroll
    /// view that is as tall as its content where there is room for it.
    pub shrinks_past_content: bool,
}

impl Style {
    /// A column that fills its parent from the corner, over whatever else its parent holds.
    pub const WHOLE_AREA: Self = Self {
        width: Length::Fill,
        height: Length::Fill,
        placing: Placing::At(Point::new(0.0, 0.0)),
        ..Self::COLUMN
    };

    /// A column as long as its children, which stretches them across.
    pub const COLUMN: Self = Self {
        direction: Direction::Column,
        width: Length::Auto,
        height: Length::Auto,
        padding: Insets::ZERO,
        gap: 0.0,
        grow: 0.0,
        shrink: 1.0,
        align_children: Alignment::Stretch,
        justify_children: Alignment::Start,
        placing: Placing::InTurn,
        wraps: false,
        shrinks_past_content: false,
    };

    /// A row as long as its children, which stretches them across.
    pub const ROW: Self = Self {
        direction: Direction::Row,
        ..Self::COLUMN
    };

    fn taffy_min_size(&self) -> taffy::Size<taffy::LengthPercentageAuto> {
        if self.shrinks_past_content {
            taffy::Size::length(0.0)
        } else {
            taffy::Size::auto()
        }
    }

    pub(crate) fn taffy_style(&self) -> taffy::Style {
        let dimension = |asked: Length| match asked {
            Length::Auto => auto(),
            Length::Fixed(pixels) => length(pixels),
            Length::Fill => percent(1.0),
        };
        let (position, inset) = match self.placing {
            Placing::InTurn => (taffy::Position::Relative, taffy::Rect::auto()),
            Placing::At(point) => (
                taffy::Position::Absolute,
                taffy::Rect {
                    left: length(point.x),
                    top: length(point.y),
                    right: auto(),
                    bottom: auto(),
                },
            ),
        };
        taffy::Style {
            flex_direction: match self.direction {
                Direction::Column => taffy::FlexDirection::Column,
                Direction::Row => taffy::FlexDirection::Row,
            },
            size: taffy::Size {
                width: dimension(self.width),
                height: dimension(self.height),
            },
            min_size: self.taffy_min_size(),
            padding: taffy::Rect {
                left: length(self.padding.left),
                right: length(self.padding.right),
                top: length(self.padding.top),
                bottom: length(self.padding.bottom),
            },
            gap: taffy::Size {
                width: length(self.gap),
                height: length(self.gap),
            },
            flex_wrap: if self.wraps {
                taffy::FlexWrap::Wrap
            } else {
                taffy::FlexWrap::NoWrap
            },
            flex_grow: self.grow,
            flex_shrink: self.shrink,
            align_items: match self.align_children {
                Alignment::Start => taffy::AlignItems::FLEX_START,
                Alignment::Centre => taffy::AlignItems::CENTER,
                Alignment::End => taffy::AlignItems::FLEX_END,
                Alignment::Stretch => taffy::AlignItems::STRETCH,
            },
            justify_content: match self.justify_children {
                Alignment::Start | Alignment::Stretch => taffy::JustifyContent::FLEX_START,
                Alignment::Centre => taffy::JustifyContent::CENTER,
                Alignment::End => taffy::JustifyContent::FLEX_END,
            },
            position,
            inset,
            ..taffy::Style::DEFAULT
        }
    }
}
