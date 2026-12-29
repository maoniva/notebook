use geometry::Point;
use host_contract::{HostRequest, TextInputDocument, TextLookUp, TextToLookUp};
use notebook_drawing::BlockLayout;
use notebook_model::TextPosition;

use super::NotebookShell;

const MOST_CHARACTERS_IN_A_LABEL: usize = 24;

impl NotebookShell {
    pub(super) fn look_up_label(&self) -> Option<String> {
        if !self.host_state_is(|host| host.abilities.text_look_up == TextLookUp::Panel) {
            return None;
        }
        let (text, _) = self.selected_text_to_look_up()?;
        let on_one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
        Some(format!("Look Up “{}”", shortened(&on_one_line)))
    }

    pub(super) fn look_up_selection(&mut self, right_clicked_at: Point) {
        let Some((text, start)) = self.selected_text_to_look_up() else {
            return;
        };
        let text_size = self
            .layouts
            .get(&start.block)
            .map_or_else(|| self.text_size(), BlockLayout::text_size);
        let baseline_start = self
            .placing_caret()
            .and_then(|placing| placing.baseline_start(start))
            .filter(|start| self.app_area_holds(*start))
            .unwrap_or(right_clicked_at);
        self.requests.push(HostRequest::LookUp(TextToLookUp {
            text,
            baseline_start,
            text_size,
        }));
    }

    fn selected_text_to_look_up(&self) -> Option<(String, TextPosition)> {
        if !self.selection_holds_characters() {
            return None;
        }
        let selected = TextInputDocument::selection(self).range();
        let text = self.text_in_range(selected);
        let from_its_first_character = text.trim_start();
        let start = selected.start.0 + text.len() - from_its_first_character.len();
        let text = from_its_first_character.trim_end();
        if text.is_empty() {
            return None;
        }
        Some((text.to_owned(), self.position_in_input(start)?))
    }

    fn app_area_holds(&self, point: Point) -> bool {
        self.host_state_is(|host| {
            (0.0..host.area.size.width).contains(&point.x)
                && (0.0..host.area.size.height).contains(&point.y)
        })
    }
}

fn shortened(text: &str) -> String {
    match text.char_indices().nth(MOST_CHARACTERS_IN_A_LABEL) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text.to_owned(),
    }
}
