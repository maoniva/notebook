use std::fmt;

use geometry::{Point, Rect, Size};
use host_contract::{Scroller, ScrollerMotion, ScrollerMove, Scrolling};

use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

/// A step about a host's named scrollers: a move of one, as the person or the platform's momentum makes it, or an
/// expectation of what the host holds or what the app asked of it. A scroller is named as the app named it, in
/// quotes when the name holds a space.
#[derive(Clone, Debug, PartialEq)]
pub enum ScrollerStep {
    Move {
        name: String,
        to: ScrollerTarget,
        motion: ScrollerMotion,
    },
    ExpectAt {
        name: String,
        offset: f64,
        extent: f64,
    },
    ExpectMoves {
        name: String,
        moves: Vec<AskedMove>,
    },
    ExpectRegion {
        name: String,
        region: Rect,
    },
    ExpectScrollBar {
        name: String,
        shown: bool,
    },
    ExpectNone(String),
}

/// Where a step moves a scroller: to an offset, or on by a distance from where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollerTarget {
    To(f64),
    By(f64),
}

impl ScrollerTarget {
    /// The offset it moves a scroller to that is at `scroller_offset`.
    pub fn offset_moved_from(self, scroller_offset: f64) -> f64 {
        match self {
            Self::To(offset) => offset,
            Self::By(distance) => scroller_offset + distance,
        }
    }
}

/// The scroller named `name` of those that live on the host.
pub fn live_scroller(
    scrollers: impl IntoIterator<Item = Scroller>,
    name: &str,
) -> Result<Scroller, String> {
    scrollers
        .into_iter()
        .find(|scroller| scroller.name.0 == name)
        .ok_or_else(|| format!("no scroller named {name:?} lives on the host"))
}

/// Checks that `scroller` is at `scroller_offset` of `extent`.
pub fn check_scroller_at(
    scroller: &Scroller,
    scroller_offset: f64,
    extent: f64,
) -> Result<(), String> {
    if (scroller.scroller_offset, scroller.extent) == (scroller_offset, extent) {
        return Ok(());
    }
    Err(format!(
        "expected the scroller {:?} at {scroller_offset} of {extent}, but it is at {} of {}",
        scroller.name.0, scroller.scroller_offset, scroller.extent
    ))
}

/// Refuses a move of a scroller on a host that owns none.
pub fn check_host_owns_scrollers(scrolling: Scrolling) -> Result<(), String> {
    if scrolling == Scrolling::HostScroller {
        return Ok(());
    }
    Err("only a host that owns its scrollers has one to move".to_owned())
}

/// A change of a scroller's offset or extent that the app asked for, with how the host applies it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AskedMove {
    pub scroller_offset: f64,
    pub extent: f64,
    pub moved: ScrollerMove,
}

impl fmt::Display for AskedMove {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let how = HOWS
            .iter()
            .find(|(_, moved)| *moved == self.moved)
            .map_or("an unknown way", |(words, _)| words);
        write!(f, "{} of {} for {how}", self.scroller_offset, self.extent)
    }
}

/// The steps about named scrollers, read beside the others.
pub const SCROLLER_STEPS: &[(&str, ReadStep)] = &[
    ("move scroller", read_move),
    ("expect scroller", read_expect_at_or_region),
    ("expect scroller moves", read_expect_moves),
    ("expect no scroller", |values| {
        Ok(Step::Scroller(ScrollerStep::ExpectNone(name(values)?)))
    }),
];

const MOTIONS: &[(&str, ScrollerMotion)] = &[
    ("dragging", ScrollerMotion::Dragging),
    ("decelerating", ScrollerMotion::Decelerating),
    ("animating", ScrollerMotion::Animating),
    ("settled", ScrollerMotion::Settled),
];

const HOWS: &[(&str, ScrollerMove)] = &[
    ("jump", ScrollerMove::Jump),
    ("animate", ScrollerMove::Animate),
    ("keep motion", ScrollerMove::KeepMotion),
];

fn name(values: &mut Values) -> Result<String, String> {
    Ok(values
        .word("a scroller's name, in quotes when it holds a space")?
        .text
        .clone())
}

fn read_move(values: &mut Values) -> Result<Step, String> {
    let name = name(values)?;
    let to = if values.next_is("by") {
        values.exactly("by")?;
        ScrollerTarget::By(values.number("a distance in pixels")?)
    } else {
        values.exactly("to")?;
        ScrollerTarget::To(values.number("an offset in pixels")?)
    };
    let motion = values.one_of("dragging, decelerating, animating or settled", MOTIONS)?;
    Ok(Step::Scroller(ScrollerStep::Move { name, to, motion }))
}

fn read_expect_at_or_region(values: &mut Values) -> Result<Step, String> {
    if values.next_is("region") {
        values.exactly("region")?;
        let name = name(values)?;
        let x = values.number("an x in pixels")?;
        let y = values.number("a y in pixels")?;
        let width = values.number("a width in pixels")?;
        let height = values.number("a height in pixels")?;
        return Ok(Step::Scroller(ScrollerStep::ExpectRegion {
            name,
            region: Rect::new(Point::new(x, y), Size::new(width, height)),
        }));
    }
    let name = name(values)?;
    if values.next_is("shows") {
        values.exactly("shows")?;
        let shown = !values.next_is("none");
        if shown {
            values.exactly("a")?;
            values.exactly("scroll")?;
            values.exactly("bar")?;
        } else {
            values.exactly("none")?;
        }
        return Ok(Step::Scroller(ScrollerStep::ExpectScrollBar {
            name,
            shown,
        }));
    }
    values.exactly("at")?;
    let offset = values.number("an offset in pixels")?;
    values.exactly("of")?;
    let extent = values.number("an extent in pixels")?;
    Ok(Step::Scroller(ScrollerStep::ExpectAt {
        name,
        offset,
        extent,
    }))
}

fn read_expect_moves(values: &mut Values) -> Result<Step, String> {
    let name = name(values)?;
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Scroller(ScrollerStep::ExpectMoves {
            name,
            moves: Vec::new(),
        }));
    }
    let mut moves = Vec::new();
    for move_words in values.rest().split(|word| !word.quoted && word.text == ",") {
        let mut move_values = Values::new(move_words);
        let scroller_offset = move_values.number("an offset in pixels")?;
        move_values.exactly("of")?;
        let extent = move_values.number("an extent in pixels")?;
        move_values.exactly("for")?;
        let how = move_values.one_of("jump, animate or keep motion", HOWS)?;
        move_values.end()?;
        moves.push(AskedMove {
            scroller_offset,
            extent,
            moved: how,
        });
    }
    Ok(Step::Scroller(ScrollerStep::ExpectMoves { name, moves }))
}
