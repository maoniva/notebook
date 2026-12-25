use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use drawing::DisplayList;
use geometry::{Point, Rect, Size, pixels_from_whole};
use interface_kit::{DrawnContent, DrawnExtent};
use notebook_drawing::{DrawnPart, DrawnPartKind, DrawnStretch};

const FARTHEST_SCROLLED_FROM_ORIGIN: u64 = 8192;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PartPlace {
    top: i32,
    kind: DrawnPartKind,
}

impl PartPlace {
    const fn of(part: &DrawnPart) -> Self {
        Self {
            top: part.stretch.top,
            kind: part.kind,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct NotebookViewContent {
    scrolled_distance_at_origin: i64,
    drawn: Vec<PartPlace>,
    extent: Option<DrawnExtent>,
    covered: DrawnStretch,
    drawing_number: u64,
    content_number: u64,
    drawn_under_number: BTreeMap<PartPlace, DrawnPart>,
    covered_under_number: Option<DrawnStretch>,
    moved_blocks: Vec<DrawnPart>,
}

#[derive(Clone, Debug, Default)]
pub struct PartsOfFrame {
    pub(super) parts: Vec<DrawnPart>,
    pub(super) covered: DrawnStretch,
}

impl PartsOfFrame {
    fn moved_blocks(&self) -> impl Iterator<Item = &DrawnPart> + Clone {
        self.parts
            .iter()
            .filter(|part| part.kind == DrawnPartKind::MovedBlock)
    }

    fn no_two_parts_share_a_place(&self) -> bool {
        let mut places = BTreeSet::new();
        self.parts_at_their_places()
            .all(|part| places.insert(PartPlace::of(part)))
    }

    fn parts_at_their_places(&self) -> impl Iterator<Item = &DrawnPart> + Clone {
        self.parts
            .iter()
            .filter(|part| part.kind != DrawnPartKind::MovedBlock)
    }
}

impl NotebookViewContent {
    pub(crate) fn draw(&self, display_list: &mut DisplayList) {
        let mut moved_blocks = self.moved_blocks.iter();
        let parts: Vec<&DrawnPart> = (self.drawn.iter())
            .filter_map(|place| {
                if place.kind == DrawnPartKind::MovedBlock {
                    moved_blocks.next()
                } else {
                    self.drawn_under_number.get(place)
                }
            })
            .collect();
        display_list.make_room_for(parts.iter().map(|part| part.items.items().len()).sum());
        for part in parts {
            for item in part.items.items() {
                display_list.push(item.clone());
            }
        }
    }

    pub(crate) const fn drawing_number(&self) -> u64 {
        self.drawing_number
    }

    pub(crate) fn drawn_content(&self, width: f32) -> DrawnContent {
        let DrawnStretch { top, bottom } = self.covered;
        DrawnContent {
            covered: Rect::new(
                Point::new(0.0, pixels_from_whole(top)),
                Size::new(width, pixels_from_whole(bottom - top)),
            ),
            content_identity: self.content_number,
        }
    }

    pub(super) const fn viewport_below_content_origin(&self, scrolled_distance: i64) -> i64 {
        scrolled_distance - self.scrolled_distance_at_origin
    }

    pub(super) fn keep_origin_near(&mut self, scrolled_distance: i64) {
        let scrolled_from_origin = self
            .viewport_below_content_origin(scrolled_distance)
            .unsigned_abs();
        let nothing_drawn = self.drawn_under_number.is_empty() && self.moved_blocks.is_empty();
        if scrolled_from_origin > FARTHEST_SCROLLED_FROM_ORIGIN
            || (nothing_drawn && scrolled_from_origin > 0)
        {
            self.scrolled_distance_at_origin = scrolled_distance;
            self.extent = None;
            self.start_new_content();
        }
    }

    pub(super) fn extent_around(
        &mut self,
        viewport: &Range<f64>,
        notebook: &Range<f64>,
    ) -> Range<f64> {
        let extent = DrawnExtent::after(self.extent, viewport, notebook);
        self.extent = Some(extent);
        extent.ends()
    }

    pub(super) fn holds(&self, part: &DrawnPart) -> bool {
        self.drawn.contains(&PartPlace::of(part))
            && self.drawn_under_number.get(&PartPlace::of(part)) == Some(part)
    }

    pub(super) fn take(&mut self, frame: PartsOfFrame) {
        if !self.would_draw_the_same(&frame) {
            self.start_new_content();
        } else if frame.covered == self.covered {
            return;
        }
        self.drawing_number += 1;
        self.covered = frame.covered;
        self.covered_under_number = Some(
            self.covered_under_number
                .map_or(frame.covered, |before| before.joined_with(frame.covered)),
        );
        debug_assert!(
            frame.no_two_parts_share_a_place(),
            "two parts of one kind lie at one place, so one would be drawn in place of the other"
        );
        self.drawn = frame.parts.iter().map(PartPlace::of).collect();
        self.moved_blocks.clear();
        for part in frame.parts {
            if part.kind == DrawnPartKind::MovedBlock {
                self.moved_blocks.push(part);
            } else {
                self.drawn_under_number.insert(PartPlace::of(&part), part);
            }
        }
    }

    pub(super) fn put_back_after_warm_up(&mut self, kept: Self) {
        if self.drawing_number != kept.drawing_number {
            *self = Self {
                drawing_number: self.drawing_number + 1,
                content_number: self.content_number + 1,
                ..kept
            };
        }
    }

    fn start_new_content(&mut self) {
        self.content_number += 1;
        self.drawn_under_number.clear();
        self.covered_under_number = None;
    }

    fn would_draw_the_same(&self, frame: &PartsOfFrame) -> bool {
        let Some(covered_before) = self.covered_under_number else {
            return false;
        };
        let drawn_before = frame
            .parts_at_their_places()
            .filter(|part| part.stretch.overlaps(covered_before));
        frame.covered.touches(covered_before)
            && frame.moved_blocks().eq(&self.moved_blocks)
            && drawn_before
                .clone()
                .all(|part| self.drawn_under_number.get(&PartPlace::of(part)) == Some(part))
            && self.parts_held_in(frame.covered)
                == drawn_before
                    .filter(|part| part.stretch.overlaps(frame.covered))
                    .count()
    }

    fn parts_held_in(&self, stretch: DrawnStretch) -> usize {
        self.drawn_under_number
            .values()
            .filter(|part| part.stretch.overlaps(stretch))
            .count()
    }
}
