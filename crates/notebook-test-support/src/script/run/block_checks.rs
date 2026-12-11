use host_contract::{EventOutcome, Key, KeyEvent, KeyState, Modifiers};
use notebook_model::NoteBlock;

use super::ScriptRun;
use crate::script::block_lines::{BlockLine, SpanLine};

impl ScriptRun {
    pub(super) fn type_text(&mut self, text: &str) -> EventOutcome {
        let mut outcome = EventOutcome::Ignored;
        for character in text.chars() {
            let typed = character.to_string();
            let pressed = KeyEvent {
                key: Key::Character(typed.clone()),
                state: KeyState::Pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
                text: Some(typed),
            };
            let released = KeyEvent {
                state: KeyState::Released,
                text: None,
                ..pressed.clone()
            };
            outcome = self.host.send_key(pressed);
            self.host.send_key(released);
        }
        outcome
    }

    pub(super) fn check_note_blocks(
        &self,
        note: usize,
        expected: &[BlockLine],
    ) -> Result<(), String> {
        let held = self.note_block_lines(note)?;
        if held == expected {
            return Ok(());
        }
        let said = |lines: &[BlockLine]| {
            lines
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        };
        Err(format!(
            "expected note {note} to hold {}, but it holds {}",
            said(expected),
            said(&held)
        ))
    }

    pub(super) fn check_note_block_ids(
        &self,
        note: usize,
        expected: &[String],
    ) -> Result<(), String> {
        let ids: Vec<String> = self
            .note_blocks(note)?
            .iter()
            .map(|note_block| note_block.block.id().to_string())
            .collect();
        if ids == expected {
            return Ok(());
        }
        let said = |ids: &[String]| {
            ids.iter()
                .map(|id| format!("\"{id}\""))
                .collect::<Vec<_>>()
                .join(", ")
        };
        Err(format!(
            "expected the blocks of note {note} to have the ids {}, but they have {}",
            said(expected),
            said(&ids)
        ))
    }

    pub(super) fn check_note_count(&self, expected: usize) -> Result<(), String> {
        let count = self.host.app().notes().len();
        if count == expected {
            Ok(())
        } else {
            Err(format!(
                "expected the notebook to hold {expected} notes, but it holds {count}"
            ))
        }
    }

    pub(in crate::script) fn note_block_lines(
        &self,
        note: usize,
    ) -> Result<Vec<BlockLine>, String> {
        Ok(self
            .note_blocks(note)?
            .iter()
            .map(|note_block| BlockLine {
                kind: note_block.block.kind(),
                indent: note_block.block.indent(),
                text: note_block.block.text().to_owned(),
                spans: note_block
                    .block
                    .spans()
                    .iter()
                    .map(SpanLine::from)
                    .collect(),
            })
            .collect())
    }

    fn note_blocks(&self, note: usize) -> Result<Vec<NoteBlock>, String> {
        let named = self.names.blocks_of(note)?;
        self.host.app().with_loaded_run(|loaded| {
            named
                .iter()
                .map(|block| {
                    loaded
                        .blocks
                        .iter()
                        .find(|note_block| note_block.block.id() == *block)
                        .cloned()
                        .ok_or_else(|| format!("the blocks of note {note} are not all loaded"))
                })
                .collect()
        })
    }

    pub(super) fn check_text_size(&self, expected: u16) -> Result<(), String> {
        let text_size = self.host.app().text_size();
        if text_size == expected {
            Ok(())
        } else {
            Err(format!(
                "expected the text size {expected}, but it is {text_size}"
            ))
        }
    }
}
