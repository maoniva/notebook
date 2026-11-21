use geometry::Rect;
use host_contract::{
    App, EventOutcome, HostEventKind, ScrollAxis, ScrollDelta, ScrollEvent, Scroller,
    ScrollerMotion, ScrollerName, Scrolling,
};

use super::TestHost;

/// How far one line of a wheel that clicks moves a platform scroller of the test host, in pixels, as an `NSScrollView`
/// moves by default.
pub const PLATFORM_WHEEL_LINE: f32 = 10.0;

impl<A: App> TestHost<A> {
    /// The scrollers that live, in the order the app first set each, as the platform's scrollers hold them: the app
    /// describes each with a `SetScroller`, and the person and the platform's momentum move its offset, which may lie
    /// past either end while the platform bounces. A host that owns no scrollers has none.
    pub fn scrollers(&self) -> &[Scroller] {
        &self.scrollers
    }

    /// The scroller of this name, or `None` when none lives.
    pub fn scroller(&self, name: ScrollerName) -> Option<Scroller> {
        self.scrollers
            .iter()
            .find(|scroller| scroller.name == name)
            .copied()
    }

    /// The scroller this one is the child of: the first set of those whose region holds its region wholly.
    pub fn parent_of(&self, name: ScrollerName) -> Option<ScrollerName> {
        let child = self.scroller(name)?;
        self.scrollers
            .iter()
            .take_while(|scroller| scroller.name != name)
            .find(|scroller| holds(scroller.region, child.region))
            .map(|scroller| scroller.name)
    }

    /// Moves the scroller named `name` to `scroller_offset`, as the person or the platform's momentum does, and sends
    /// the move.
    ///
    /// # Panics
    ///
    /// Panics unless the host owns its scrollers and one of that name lives.
    pub fn move_scroller(
        &mut self,
        name: ScrollerName,
        scroller_offset: f64,
        motion: ScrollerMotion,
    ) -> EventOutcome {
        assert_eq!(
            self.state.abilities.scrolling,
            Scrolling::HostScroller,
            "only a host that owns its scrollers moves one"
        );
        let scroller = self
            .scrollers
            .iter_mut()
            .find(|scroller| scroller.name == name)
            .unwrap_or_else(|| panic!("no scroller named {:?} lives to move", name.0));
        scroller.scroller_offset = scroller_offset;
        self.deliver(HostEventKind::ScrollerMoved {
            scroller: name,
            scroller_offset,
            motion,
        })
    }

    /// Turns a wheel as the platform's scrollers take it, on a host that owns its scrollers: the last set of the
    /// scrollers under the wheel's place takes it when it is mostly along its axis, and hands it to its parent
    /// otherwise. A line is [`PLATFORM_WHEEL_LINE`] pixels. The scroller moves, kept between its ends, and the move is
    /// sent settled, as a wheel with no gesture leaves it; a wheel that moves no scroller sends nothing and gives
    /// `Ignored`.
    ///
    /// # Panics
    ///
    /// Panics unless the host owns its scrollers.
    pub fn turn_platform_wheel(&mut self, scroll: ScrollEvent) -> EventOutcome {
        assert_eq!(
            self.state.abilities.scrolling,
            Scrolling::HostScroller,
            "only a host that owns its scrollers turns them with a wheel"
        );
        let delta = match scroll.delta {
            ScrollDelta::Lines(lines) => {
                geometry::Vector::new(lines.x * PLATFORM_WHEEL_LINE, lines.y * PLATFORM_WHEEL_LINE)
            }
            ScrollDelta::Pixels(pixels) => pixels,
        };
        let mut under = self
            .scrollers
            .iter()
            .rev()
            .find(|scroller| scroller.region.contains(scroll.position))
            .map(|scroller| scroller.name);
        while let Some(name) = under {
            let Some(scroller) = self.scroller(name) else {
                break;
            };
            let (along, across, length) = match scroller.axis {
                ScrollAxis::Vertical => (delta.y, delta.x, scroller.region.size.height),
                ScrollAxis::Horizontal => (delta.x, delta.y, scroller.region.size.width),
            };
            if along.abs() > across.abs() {
                let farthest = (scroller.extent - f64::from(length)).max(0.0);
                let offset = (scroller.scroller_offset + f64::from(along)).clamp(0.0, farthest);
                if offset.total_cmp(&scroller.scroller_offset).is_eq() {
                    return EventOutcome::Ignored;
                }
                return self.move_scroller(name, offset, ScrollerMotion::Settled);
            }
            under = self.parent_of(name);
        }
        EventOutcome::Ignored
    }

    pub(super) fn set_scroller(&mut self, scroller: Scroller) {
        assert_eq!(
            self.state.abilities.scrolling,
            Scrolling::HostScroller,
            "the app set a scroller on a host that owns none"
        );
        match self
            .scrollers
            .iter_mut()
            .find(|kept| kept.name == scroller.name)
        {
            Some(kept) => *kept = scroller,
            None => self.scrollers.push(scroller),
        }
    }

    pub(super) fn check_scrollers_nest(&self) {
        for (place, later) in self.scrollers.iter().enumerate() {
            for earlier in &self.scrollers[..place] {
                assert!(
                    !overlap(earlier.region, later.region) || holds(earlier.region, later.region),
                    "the app set the scroller {:?} at {:?}, overlapping the scroller {:?} at {:?}, which it does not \
                     nest in",
                    later.name.0,
                    later.region,
                    earlier.name.0,
                    earlier.region
                );
            }
        }
    }
}

fn holds(outer: Rect, inner: Rect) -> bool {
    inner.origin.x >= outer.origin.x
        && inner.origin.y >= outer.origin.y
        && inner.origin.x + inner.size.width <= outer.origin.x + outer.size.width
        && inner.origin.y + inner.size.height <= outer.origin.y + outer.size.height
}

fn overlap(one: Rect, other: Rect) -> bool {
    one.origin.x < other.origin.x + other.size.width
        && other.origin.x < one.origin.x + one.size.width
        && one.origin.y < other.origin.y + other.size.height
        && other.origin.y < one.origin.y + one.size.height
}
