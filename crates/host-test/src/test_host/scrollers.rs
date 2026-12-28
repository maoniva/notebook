use std::time::Duration;

use geometry::{Point, Rect, Vector};
use host_contract::{
    App, EventOutcome, HitKind, HostEventKind, Modifiers, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase, ScrollAxis, ScrollDelta, ScrollEvent, ScrollPhase, Scroller,
    ScrollerMotion, ScrollerName, Scrolling, SheetArea,
};

use super::{PlatformSelectionDrag, TestHost};

/// How far one line of a wheel that clicks moves a platform scroller of the test host, in pixels, as an `NSScrollView`
/// moves by default.
pub const PLATFORM_WHEEL_LINE: f32 = 10.0;

const PAN_PASSED_ON_AFTER: f32 = 12.0;
const PANNING_FINGER: PointerId = PointerId(900);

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

    /// Turns a wheel or moves fingers on a trackpad as the platform's scrollers take them, on a host that owns its
    /// scrollers: the last set of the scrollers under the place takes the input when it is mostly along its axis, and
    /// hands it to its parent otherwise. A line is [`PLATFORM_WHEEL_LINE`] pixels. The scroller moves, kept between
    /// its ends, and the move is sent settled for a wheel with no gesture and dragging for the fingers, settled as they
    /// lift.
    ///
    /// Input across the axis of every scroller it could go to, or where no scroller lies, reaches the app as it came
    /// (`docs/design/host-contract.md`, "What no scroller takes reaches the app"): a wheel's click decided alone, and
    /// the fingers decided once, at their first move, with `FingerStart` sent then, and kept to their lift.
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
        let moved = delta.x != 0.0 || delta.y != 0.0;
        if scroll.phase == ScrollPhase::Wheel && !self.scroller_pan_begins(scroll.position, delta) {
            return self.deliver(HostEventKind::Scroll(scroll));
        }
        if scroll.phase == ScrollPhase::FingerStart {
            self.fingers_passed_on = None;
            self.fingers_at = scroll.position;
        }
        if scroll.phase != ScrollPhase::Wheel {
            if self.fingers_passed_on.is_none() && moved {
                let passed_on = !self.scroller_pan_begins(self.fingers_at, delta);
                self.fingers_passed_on = Some(passed_on);
                if passed_on {
                    self.deliver(HostEventKind::Scroll(ScrollEvent {
                        delta: ScrollDelta::Pixels(geometry::Vector::new(0.0, 0.0)),
                        phase: ScrollPhase::FingerStart,
                        ..scroll
                    }));
                }
            }
            if self.fingers_passed_on == Some(true) {
                let phase = if scroll.phase == ScrollPhase::FingerEnd {
                    ScrollPhase::FingerEnd
                } else {
                    ScrollPhase::FingerMove
                };
                return self.deliver(HostEventKind::Scroll(ScrollEvent { phase, ..scroll }));
            }
        }
        let motion = match scroll.phase {
            ScrollPhase::FingerStart | ScrollPhase::FingerMove => ScrollerMotion::Dragging,
            ScrollPhase::Wheel | ScrollPhase::FingerEnd => ScrollerMotion::Settled,
        };
        let at = if scroll.phase == ScrollPhase::Wheel {
            scroll.position
        } else {
            self.fingers_at
        };
        let Some((name, offset)) = self.scroller_taking(at, delta, true) else {
            return EventOutcome::Ignored;
        };
        self.move_scroller(name, offset, motion)
    }

    /// Pans a finger from `start` by `movement` as the platform's scrollers take the pan, on a host that owns its
    /// scrollers, and the content under the finger follows it. The last set of the scrollers under the start takes the
    /// pan when it is mostly along its axis, and hands it to its parent otherwise; a pan that starts where the app
    /// answers `HitKind::Toolbar` goes to no parent, so only a child scroller over the toolbar, such as its row, takes
    /// one, along its axis. The scroller moves, kept between its ends, and the move is sent dragging and then settled;
    /// a pan that moves no scroller sends nothing but what is said below, and gives `Ignored` unless the app is sent
    /// the whole touch and handles any of it.
    ///
    /// Off the toolbar, no scroller's pan begins for a pan across the axis of every scroller it could go to, for one
    /// that starts where no scroller lies, or for any that starts where the app answers `HitKind::KeepsPans`. The touch
    /// of such a pan goes on to the app as a finger's pointer: down at `start`, moved 12 along the pan and then to its
    /// end, and lifted there, all at the same time.
    ///
    /// Nor does the first scroller's pan begin for one that starts where the app answers `HitKind::Control`, over no
    /// child scroller, and takes the finger as it goes down: the finger stays the app's, moving and lifting as above.
    /// Where the app does not take that `Down`, or answers `HitKind::ControlLettingPans`, the pan begins: the app is
    /// sent the finger's `Down` and then its `Cancel`, and the scroller moves unless it is already at the end the pan
    /// goes towards.
    ///
    /// The platform's selection gestures keep a pan that starts where the app answers `HitKind::SelectionHandle`, and
    /// any while the platform drags the selection: it sends nothing and gives `Ignored`.
    ///
    /// A pan that starts on the sheet and goes mostly down dismisses the sheet, as [`dismiss_sheet`](Self::dismiss_sheet)
    /// does, unless a scroller under it can go back, which then moves instead. Where the app answers
    /// `HitKind::Toolbar` or `HitKind::KeepsPans`, or `HitKind::Control` with no scroller there, no pan begins and the
    /// touch goes on to the app. When a pan does begin on the sheet, the app is sent the finger's `Down` and then its
    /// `Cancel`, wherever it started, since the platform's sheet passes the app every finger on it.
    ///
    /// # Panics
    ///
    /// Panics unless the host owns its scrollers.
    pub fn pan_platform_finger(&mut self, start: Point, movement: Vector) -> EventOutcome {
        assert_eq!(
            self.state.abilities.scrolling,
            Scrolling::HostScroller,
            "only a host that owns its scrollers pans them with a finger"
        );
        let kind = self.app.hit_kind(start);
        if kind == HitKind::SelectionHandle
            || self.selection_drag == PlatformSelectionDrag::UnderWay
        {
            return EventOutcome::Ignored;
        }
        let keeps_pans = kind == HitKind::KeepsPans
            || (kind == HitKind::Toolbar && SheetArea::is_place_of(start));
        if keeps_pans {
            return self.pass_on_pan(start, movement);
        }
        let hands_on_to_parent = kind != HitKind::Toolbar;
        let content_moves = Vector::new(-movement.x, -movement.y);
        if hands_on_to_parent && self.pan_dismisses_sheet(start, movement, kind) {
            self.tell_of_finger_the_pan_takes(start);
            return self.dismiss_sheet();
        }
        if hands_on_to_parent && !self.scroller_pan_begins(start, content_moves) {
            return self.pass_on_pan(start, movement);
        }
        if SheetArea::is_place_of(start) {
            self.tell_of_finger_the_pan_takes(start);
            return self.pan_scroller(start, content_moves, hands_on_to_parent);
        }
        let may_keep_finger =
            kind == HitKind::Control && self.only_the_first_scroller_lies_at(start);
        if may_keep_finger || kind == HitKind::ControlLettingPans {
            let down = self.send_panning_finger(PointerPhase::Down, start);
            if may_keep_finger && down == EventOutcome::Handled {
                self.move_and_lift_panning_finger(start, movement);
                return EventOutcome::Handled;
            }
            self.send_panning_finger(PointerPhase::Cancel, start);
        }
        self.pan_scroller(start, content_moves, hands_on_to_parent)
    }

    fn tell_of_finger_the_pan_takes(&mut self, start: Point) {
        self.send_panning_finger(PointerPhase::Down, start);
        self.send_panning_finger(PointerPhase::Cancel, start);
    }

    fn pan_scroller(
        &mut self,
        start: Point,
        content_moves: Vector,
        hands_on_to_parent: bool,
    ) -> EventOutcome {
        let Some((name, offset)) = self.scroller_taking(start, content_moves, hands_on_to_parent)
        else {
            return EventOutcome::Ignored;
        };
        self.move_scroller(name, offset, ScrollerMotion::Dragging);
        self.move_scroller(name, offset, ScrollerMotion::Settled)
    }

    fn scroller_pan_begins(&self, position: Point, delta: Vector) -> bool {
        let mut under = self
            .scrollers
            .iter()
            .rev()
            .find(|scroller| scroller.region.contains(position))
            .map(|scroller| scroller.name);
        while let Some(name) = under {
            let Some(scroller) = self.scroller(name) else {
                return false;
            };
            let (along, across) = match scroller.axis {
                ScrollAxis::Vertical => (delta.y, delta.x),
                ScrollAxis::Horizontal => (delta.x, delta.y),
            };
            if along.abs() > across.abs() {
                return true;
            }
            under = self.parent_of(name);
        }
        false
    }

    fn pan_dismisses_sheet(&self, start: Point, movement: Vector, kind: HitKind) -> bool {
        let mut under = self
            .scrollers
            .iter()
            .filter(|scroller| scroller.region.contains(start))
            .peekable();
        let finger_is_the_app_s = kind == HitKind::Control && under.peek().is_none();
        self.state.sheet.is_some()
            && SheetArea::is_place_of(start)
            && movement.y > movement.x.abs()
            && !finger_is_the_app_s
            && under.all(|scroller| {
                scroller.axis == ScrollAxis::Horizontal || scroller.scroller_offset <= 0.0
            })
    }

    fn only_the_first_scroller_lies_at(&self, position: Point) -> bool {
        self.scrollers.split_first().is_some_and(|(first, others)| {
            first.region.contains(position)
                && !others.iter().any(|other| other.region.contains(position))
        })
    }

    fn pass_on_pan(&mut self, start: Point, movement: Vector) -> EventOutcome {
        let down = self.send_panning_finger(PointerPhase::Down, start);
        let rest = self.move_and_lift_panning_finger(start, movement);
        if down == EventOutcome::Handled {
            down
        } else {
            rest
        }
    }

    fn move_and_lift_panning_finger(&mut self, start: Point, movement: Vector) -> EventOutcome {
        let length = movement.x.hypot(movement.y);
        let share = if length > 0.0 {
            PAN_PASSED_ON_AFTER.min(length) / length
        } else {
            0.0
        };
        let started = Point::new(
            movement.x.mul_add(share, start.x),
            movement.y.mul_add(share, start.y),
        );
        let end = Point::new(start.x + movement.x, start.y + movement.y);
        let mut outcome = EventOutcome::Ignored;
        for (phase, position) in [
            (PointerPhase::Move, started),
            (PointerPhase::Move, end),
            (PointerPhase::Up, end),
        ] {
            if self.send_panning_finger(phase, position) == EventOutcome::Handled {
                outcome = EventOutcome::Handled;
            }
        }
        outcome
    }

    fn send_panning_finger(&mut self, phase: PointerPhase, position: Point) -> EventOutcome {
        self.send_pointer(PointerEvent {
            pointer: PANNING_FINGER,
            kind: PointerKind::Finger,
            phase,
            position,
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            modifiers: Modifiers::NONE,
            told_late_by: Duration::ZERO,
        })
    }

    fn scroller_taking(
        &self,
        position: Point,
        delta: Vector,
        hands_on_to_parent: bool,
    ) -> Option<(ScrollerName, f64)> {
        let mut under = self
            .scrollers
            .iter()
            .rev()
            .find(|scroller| scroller.region.contains(position))
            .map(|scroller| scroller.name);
        while let Some(name) = under {
            let scroller = self.scroller(name)?;
            let parent = self.parent_of(name);
            if !hands_on_to_parent && parent.is_none() {
                return None;
            }
            let (along, across, length) = match scroller.axis {
                ScrollAxis::Vertical => (delta.y, delta.x, scroller.region.size.height),
                ScrollAxis::Horizontal => (delta.x, delta.y, scroller.region.size.width),
            };
            if along.abs() > across.abs() {
                let farthest = (scroller.extent - f64::from(length)).max(0.0);
                let offset = (scroller.scroller_offset + f64::from(along)).clamp(0.0, farthest);
                return offset
                    .total_cmp(&scroller.scroller_offset)
                    .is_ne()
                    .then_some((name, offset));
            }
            under = hands_on_to_parent.then_some(parent).flatten();
        }
        None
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
