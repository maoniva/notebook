use geometry::{Point, whole_pixels_at_most};

use super::{ScriptRun, joined};
use host_contract::Frame;
use notebook_app::NotebookApp;

use notebook_drawing::Typography;

use crate::drawn_items::{drawn_items, placed_glyph_runs};
use crate::script::drawn_blocks::{BlockCorner, DrawnBlockTexts, label_of};
use crate::script::drawn_fills::carets_of;
use crate::script::drawn_in_steps::theme_colour;

impl ScriptRun {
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
        let appearance = self.host.state().preferences.appearance;
        let ink = theme_colour("ink", appearance).ok_or("no theme names a colour \"ink\"")?;
        let caret_width =
            f32::from(Typography::at_text_size(self.host.app().text_size()).caret_width);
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
        self.note_frame_drawn();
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
        if !self.host.has_drawn_frame() {
            return Err("expected blocks drawn, but no frame has been drawn".to_owned());
        }
        if self.host.app().drawn_blocks().is_empty() {
            return Err("expected blocks drawn, but the last frame drew none".to_owned());
        }
        Ok(())
    }

    pub(super) fn check_block_tops(&self, expected: &[u64]) -> Result<(), String> {
        let expected_text = joined(expected.iter());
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
                let recorded_at = app
                    .blocks_drawn_at()
                    .iter()
                    .find(|(block, _)| *block == placed.block)
                    .map(|(_, at)| *at);
                let moved_from_its_place = recorded_at.is_some_and(|at| {
                    block_top_of(at.y, viewport_offset, bounce) != placed.block_top
                });
                if moved_from_its_place {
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
        let drawn = list_numbers_drawn(frame, self.host.app());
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

fn block_top_of(screen_y: f32, viewport_offset: u64, bounce: i32) -> u64 {
    let screen_top = -i64::from(whole_pixels_at_most(SCREEN_PIXEL_SLACK - screen_y));
    let block_top = i128::from(screen_top) + i128::from(viewport_offset) + i128::from(bounce);
    u64::try_from(block_top).unwrap_or(0)
}

const SCREEN_PIXEL_SLACK: f32 = 0.001;

fn list_numbers_drawn(frame: &Frame, app: &NotebookApp) -> Vec<u32> {
    let runs = placed_glyph_runs(frame);
    let texts = DrawnBlockTexts::of(frame);
    app.drawn_blocks()
        .iter()
        .filter_map(|placed| {
            let label = label_of(placed.block);
            let text_left = texts.text_corner(placed.block)?.x;
            runs.iter()
                .filter(|run| run.label == Some(label) && run.origin.x < text_left)
                .find_map(|marker| marker.characters().strip_suffix('.')?.parse().ok())
        })
        .collect()
}
