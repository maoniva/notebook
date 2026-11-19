use geometry::Rect;
use notebook_editor::ActionRow;

use super::ScriptRun;

impl ScriptRun {
    pub(super) fn check_control(
        &self,
        row: &ActionRow,
        expected: Option<Rect>,
    ) -> Result<(), String> {
        let expected_text = expected.map_or_else(
            || format!("no control for \"{}\"", row.name),
            |rect| format!("the control for \"{}\" at {}", row.name, rect_words(rect)),
        );
        if !self.host.has_drawn_frame() {
            return Err(format!(
                "expected {expected_text}, but no frame has been drawn"
            ));
        }
        let drawn = self
            .host
            .app()
            .drawn_controls()
            .into_iter()
            .find(|(action_name, _)| *action_name == row.name)
            .map(|(_, rect)| rect);
        match (drawn, expected) {
            (None, None) => Ok(()),
            (Some(drawn), Some(expected)) if drawn == expected => Ok(()),
            (None, Some(_)) => Err(format!(
                "expected {expected_text}, but the last frame drew none"
            )),
            (Some(drawn), _) => Err(format!(
                "expected {expected_text}, but the last frame drew it at {}",
                rect_words(drawn)
            )),
        }
    }

    pub(super) fn check_notebook_height(&self, expected: u64) -> Result<(), String> {
        match self.host.app().notebook_height() {
            None => Err(format!(
                "expected the notebook height {expected}, but the notebook view is not open"
            )),
            Some(height) if height == expected => Ok(()),
            Some(height) => Err(format!(
                "expected the notebook height {expected}, but it is {height}"
            )),
        }
    }
}

fn rect_words(rect: Rect) -> String {
    format!(
        "{} {}, {} by {}",
        rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
    )
}
