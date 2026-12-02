use geometry::Rect;
use host_contract::{InputOffset, InputRange, TextInputDocument};

use super::ScriptRun;
use crate::drawn_items::drawn_items;
use crate::script::drawn_fills::fills_of;
use crate::script::drawn_in_steps::theme_colour;
use crate::script::steps::DrawnFill;

impl ScriptRun {
    pub(super) fn check_composing_range(&self, expected: Option<InputRange>) -> Result<(), String> {
        let said = |range: Option<InputRange>| {
            range.map_or_else(
                || "no composing range".to_owned(),
                |range| format!("the composing range {} to {}", range.start.0, range.end.0),
            )
        };
        let composing_range = self.host.app().composing_range();
        if composing_range == expected {
            return Ok(());
        }
        Err(format!(
            "expected {}, but there is {}",
            said(expected),
            said(composing_range)
        ))
    }

    pub(super) fn check_input_text(&self, expected: &str) -> Result<(), String> {
        let app = self.host.app();
        let input_text = app.text_in_range(InputRange {
            start: InputOffset(0),
            end: app.text_len(),
        });
        if input_text == expected {
            return Ok(());
        }
        Err(format!(
            "expected the input text {expected:?}, but it is {input_text:?}"
        ))
    }

    pub(super) fn check_caret_rect_answered(
        &self,
        offset: InputOffset,
        expected: Rect,
    ) -> Result<(), String> {
        let answered = self.host.app().caret_rect(offset);
        if answered == expected {
            return Ok(());
        }
        Err(format!(
            "expected the caret rect at {} answered at {}, but it was answered at {}",
            offset.0,
            said_rect(expected),
            said_rect(answered)
        ))
    }

    pub(super) fn check_fills_drawn(
        &self,
        fill: DrawnFill,
        expected: &[Rect],
    ) -> Result<(), String> {
        let what = match fill {
            DrawnFill::Selection => "the selection",
            DrawnFill::FoundWord => "the found word",
        };
        let Some(frame) = self.host.last_frame() else {
            return Err(format!(
                "expected {what} drawn, but no frame has been drawn"
            ));
        };
        let colour_name = match fill {
            DrawnFill::Selection => "selection",
            DrawnFill::FoundWord => "found word",
        };
        let colour = theme_colour(colour_name, self.host.state().preferences.appearance)
            .ok_or_else(|| format!("no theme names a colour \"{colour_name}\""))?;
        let drawn = fills_of(&drawn_items(frame), colour);
        if drawn == expected {
            return Ok(());
        }
        let said = |rects: &[Rect]| {
            if rects.is_empty() {
                return "none".to_owned();
            }
            rects
                .iter()
                .map(|rect| said_rect(*rect))
                .collect::<Vec<_>>()
                .join(", ")
        };
        Err(format!(
            "expected {what} drawn {}, but the last frame drew {}",
            said(expected),
            said(&drawn)
        ))
    }

    pub(super) fn check_selection_rects_answered(&self, expected: &[Rect]) -> Result<(), String> {
        let app = self.host.app();
        let selection = TextInputDocument::selection(app);
        let range = InputRange {
            start: selection.anchor.min(selection.head),
            end: selection.anchor.max(selection.head),
        };
        let answered: Vec<Rect> = app
            .line_rects(range)
            .into_iter()
            .map(|line| line.rect)
            .collect();
        if answered == expected {
            return Ok(());
        }
        let said = |rects: &[Rect]| {
            rects
                .iter()
                .map(|rect| said_rect(*rect))
                .collect::<Vec<_>>()
                .join(", ")
        };
        Err(format!(
            "expected the selection rects answered {}, but they were {}",
            said(expected),
            said(&answered)
        ))
    }
}

fn said_rect(rect: Rect) -> String {
    format!(
        "{} {} {} by {}",
        rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
    )
}
