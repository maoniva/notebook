use geometry::{Point, whole_pixels_at_most};

use super::{ScriptRun, joined};
use host_contract::Frame;

use notebook_drawing::{TypeSettings, Typography, note_date_label};

use crate::drawn_items::{drawn_items, placed_glyph_runs};
use crate::script::drawn_blocks::{BlockCorner, DrawnBlockTexts};
use crate::script::drawn_fills::carets_of;
use crate::script::drawn_in_steps::themes;
use crate::script::expectations::ExpectedNoteDate;
use crate::script::frame_checks::{
    check_actions_applied, check_layer_groups_covering, said_drawn_again,
};

impl ScriptRun {
    pub(super) fn check_no_block_drawn_again(&self) -> Result<(), String> {
        let count = self.host.app().blocks_drawn_again().len();
        if count == 0 {
            return Ok(());
        }
        Err(format!(
            "expected no block drawn again, but the last frame drew {count} blocks again"
        ))
    }

    pub(super) fn check_drawn_again(&self, expected: &[String]) -> Result<(), String> {
        let drawn = self.host.app().drawn_again();
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected {}, but the last frame drew {}",
            said_drawn_again(expected),
            said_drawn_again(drawn)
        ))
    }

    pub(super) fn check_actions_applied(&self, expected: &[String]) -> Result<(), String> {
        check_actions_applied(self.host.app().actions_applied(), expected)
    }

    pub(super) fn check_layer_groups(&self, expected: &[geometry::Rect]) -> Result<(), String> {
        check_layer_groups_covering(self.host.last_frame(), expected)
    }

    pub(super) fn check_caret_drawn(&self, expected: Option<Point>) -> Result<(), String> {
        let said = |place: Option<Point>| {
            place.map_or_else(
                || "no caret".to_owned(),
                |place| format!("the caret at {} {}", place.x, place.y),
            )
        };
        let Some(frame) = self.host.last_frame() else {
            return Err(format!(
                "expected {} drawn, but no frame has been drawn",
                said(expected)
            ));
        };
        let appearance = self.appearance_drawn_in();
        let ink = themes(appearance).0.ink;
        let caret_width = f32::from(
            Typography::of(TypeSettings::at_text_size(self.host.app().text_size())).caret_width,
        );
        let carets: Vec<Point> = carets_of(&drawn_items(frame), ink, caret_width)
            .into_iter()
            .map(|rect| rect.origin)
            .collect();
        let drawn = match expected {
            Some(place) if carets.contains(&place) => return Ok(()),
            None if carets.is_empty() => return Ok(()),
            _ => carets.first().copied(),
        };
        Err(format!(
            "expected {} drawn, but the last frame drew {}",
            said(expected),
            said(drawn)
        ))
    }

    pub(super) fn check_same_frame_drawn_again(&mut self) -> Result<(), String> {
        let said = "expected drawing again to give the same frame";
        let before = self
            .host
            .last_frame_image()
            .map_err(|why| format!("{said}, but {why}"))?
            .ok_or_else(|| format!("{said}, but no frame has been drawn"))?;
        self.host.force_frame()?;
        self.note_frame_drawn()?;
        let again = self
            .host
            .last_frame_image()
            .map_err(|why| format!("{said}, but {why}"))?
            .ok_or_else(|| format!("{said}, but the host kept no frame"))?;
        if (before.width(), before.height()) != (again.width(), again.height()) {
            return Err(format!(
                "{said}, but the first was {} by {} and the second is {} by {}",
                before.width(),
                before.height(),
                again.width(),
                again.height()
            ));
        }
        let differing_pixels = before
            .premultiplied_rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(again.premultiplied_rgba().as_chunks::<4>().0)
            .filter(|(first, second)| first != second)
            .count();
        if differing_pixels == 0 {
            return Ok(());
        }
        Err(format!("{said}, but {differing_pixels} pixels differ"))
    }

    pub(super) fn check_paper_drawn(&self, expected: u32) -> Result<(), String> {
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected paper in place of blocks {expected} pixels, but no frame has been drawn"
            ));
        }
        let drawn = self.host.app().drawn_paper_in_place_of_blocks();
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected paper in place of blocks {expected} pixels, but the last frame drew {drawn}"
        ))
    }

    pub(super) fn check_blocks_drawn(&self) -> Result<(), String> {
        let Some(frame) = self.host.last_frame() else {
            return Err("expected blocks drawn, but no frame has been drawn".to_owned());
        };
        if DrawnBlockTexts::of(frame)
            .texts_that_show()
            .next()
            .is_none()
        {
            return Err("expected blocks drawn, but the last frame drew none".to_owned());
        }
        Ok(())
    }

    pub(super) fn check_block_tops(&self, expected: &[u64]) -> Result<(), String> {
        let expected_text = if expected.is_empty() {
            "none".to_owned()
        } else {
            joined(expected.iter())
        };
        let Some(frame) = self.host.last_frame() else {
            return Err(format!(
                "expected the block tops {expected_text}, but no frame has been drawn"
            ));
        };
        let app = self.host.app();
        let texts = DrawnBlockTexts::of(frame);
        let viewport_offset = app.drawn_viewport_offset();
        let bounce = app.drawn_bounce();
        let drawn: Vec<u64> = app
            .drawn_blocks()
            .iter()
            .filter_map(|placed| {
                let (_, recorded_at) = app
                    .blocks_drawn_at()
                    .into_iter()
                    .find(|(block, _)| *block == placed.block)?;
                if block_top_of(recorded_at.y, viewport_offset, bounce) != placed.block_top {
                    return Some(placed.block_top);
                }
                match texts.corner_of(app, placed.block, Point::default()) {
                    BlockCorner::Read(corner) => {
                        Some(block_top_of(corner.y, viewport_offset, bounce))
                    }
                    BlockCorner::Recorded(_) => Some(placed.block_top),
                    BlockCorner::NotDrawn => None,
                }
            })
            .collect();
        if drawn == expected {
            return Ok(());
        }
        let drawn_text = if drawn.is_empty() {
            "no blocks".to_owned()
        } else {
            joined(drawn.iter())
        };
        Err(format!(
            "expected the block tops {expected_text}, but the last frame drew {drawn_text}"
        ))
    }

    pub(super) fn check_note_dates(&self, expected: &[ExpectedNoteDate]) -> Result<(), String> {
        let Some(frame) = self.host.last_frame() else {
            return Err(format!(
                "expected {}, but no frame has been drawn",
                said_note_dates(expected)
            ));
        };
        let runs = placed_glyph_runs(frame);
        let drawn: Vec<ExpectedNoteDate> = self
            .host
            .app()
            .notes()
            .iter()
            .filter_map(|note| {
                let label = Some(note_date_label(note.id));
                let own: Vec<_> = (runs.iter())
                    .filter(|run| run.shows && run.label == label)
                    .collect();
                Some(ExpectedNoteDate {
                    words: own.iter().map(|run| run.characters()).collect(),
                    at: own.first()?.origin,
                })
            })
            .collect();
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected {}, but the last frame's are {}",
            said_note_dates(expected),
            said_note_dates(&drawn)
        ))
    }

    pub(super) fn check_list_numbers(&self, expected: &[u32]) -> Result<(), String> {
        let shown = |numbers: &[u32]| {
            if numbers.is_empty() {
                "none".to_owned()
            } else {
                joined(numbers.iter())
            }
        };
        let Some(frame) = self.host.last_frame() else {
            return Err(format!(
                "expected the list numbers {}, but no frame has been drawn",
                shown(expected)
            ));
        };
        let drawn = list_numbers_drawn(frame);
        if drawn == expected {
            return Ok(());
        }
        Err(format!(
            "expected the list numbers {}, but the last frame drew {}",
            shown(expected),
            shown(&drawn)
        ))
    }
}

fn said_note_dates(note_dates: &[ExpectedNoteDate]) -> String {
    if note_dates.is_empty() {
        return "no drawn note dates".to_owned();
    }
    let each = note_dates.iter().map(|note_date| {
        let ExpectedNoteDate { words, at } = note_date;
        format!("\"{words}\" at {} {}", at.x, at.y)
    });
    format!("drawn note dates {}", each.collect::<Vec<_>>().join(", "))
}

pub(super) fn block_top_of(screen_y: f32, viewport_offset: u64, bounce: i32) -> u64 {
    let screen_top = -i64::from(whole_pixels_at_most(SCREEN_PIXEL_SLACK - screen_y));
    let block_top = i128::from(screen_top) + i128::from(viewport_offset) + i128::from(bounce);
    u64::try_from(block_top).unwrap_or(0)
}

const SCREEN_PIXEL_SLACK: f32 = 0.001;

fn list_numbers_drawn(frame: &Frame) -> Vec<u32> {
    let runs = placed_glyph_runs(frame);
    DrawnBlockTexts::of(frame)
        .texts_that_show()
        .filter_map(|drawn| {
            runs.iter()
                .filter(|run| run.label == Some(drawn.label) && run.origin.x < drawn.text_corner.x)
                .find_map(|marker| marker.characters().strip_suffix('.')?.parse().ok())
        })
        .collect()
}
