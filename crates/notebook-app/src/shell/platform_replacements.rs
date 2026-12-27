use host_contract::{CorrectedWords, RequestId, ServiceRequest, ServiceResult};
use notebook_editor::{
    Action, CaretAfterReplacements, NamedAction, ReplaceablePlace, Replacement, StretchOfBlock,
    TextRange, TypedChange, TypedPiece, typed_pieces,
};
use notebook_model::{BlockId, TextOffset, TextPosition};

use super::NotebookShell;
use super::applying::Watched;
use super::editing::ChangeToLayOut;

#[derive(Clone, Debug)]
pub(super) struct ChangedText {
    block: BlockId,
    before: Option<String>,
}

impl NotebookShell {
    pub(super) fn note_texts_about_to_change(&mut self, change: &ChangeToLayOut<'_>) {
        if !self.asks_about_typed_text() {
            return;
        }
        let put = change
            .put
            .iter()
            .map(|put| (put.block.id(), Some(put.block.text())));
        let removed = change.remove.iter().map(|block| (*block, None));
        for (block, text) in put.chain(removed) {
            let before = self.loaded_block(block).map(notebook_model::Block::text);
            let is_noted = self
                .spelling
                .changed_texts
                .iter()
                .any(|changed| changed.block == block);
            if before == text || is_noted {
                continue;
            }
            let before = before.map(str::to_owned);
            self.spelling
                .changed_texts
                .push(ChangedText { block, before });
        }
    }

    pub(super) fn blocks_losing_a_line_break(&self, removed: &[BlockId]) -> Vec<BlockId> {
        if removed.is_empty() || !self.asks_about_typed_text() {
            return Vec::new();
        }
        let pairs = self.library.loaded_run().blocks.windows(2);
        pairs
            .filter(|pair| pair[0].note == pair[1].note)
            .filter(|pair| pair.iter().any(|held| removed.contains(&held.block.id())))
            .flatten()
            .map(|held| held.block.id())
            .collect()
    }

    pub(super) fn forget_typed_text_a_remote_change_reached(
        &mut self,
        losing_a_line_break: &[BlockId],
    ) {
        let changed = std::mem::take(&mut self.spelling.changed_texts);
        self.spelling.typed_text.forget_in(|block| {
            losing_a_line_break.contains(&block)
                || changed.iter().any(|changed| changed.block == block)
        });
    }

    fn forget_typed_text_in(&mut self, changed: &[ChangedText]) {
        if changed.is_empty() {
            return;
        }
        let moves_a_line_break = changed
            .iter()
            .any(|changed| changed.before.is_none() || self.loaded_block(changed.block).is_none());
        let caret_block = self.caret_in_text().map(|(block, _)| block);
        self.spelling.typed_text.forget_in(|block| {
            changed.iter().any(|changed| changed.block == block)
                || (moves_a_line_break && caret_block == Some(block))
        });
    }

    fn caret_in_text(&self) -> Option<(BlockId, usize)> {
        let caret = self.model.text_selection()?.caret_position()?;
        Some((caret.block, caret.text_offset.get()))
    }

    pub(super) fn follow_typed_text(&mut self, before: &Watched) {
        if !self.asks_about_typed_text() {
            return;
        }
        let changed = std::mem::take(&mut self.spelling.changed_texts);
        let composing = self.model.composition().is_some();
        let to_ask = match &before.action {
            Action::MakeReplacements {
                replacements,
                caret: CaretAfterReplacements::AfterNewText,
                known_to_text_input: true,
            } if self.corrects_text_just_typed(replacements) => {
                self.follow_text_input_change(before, &changed)
            }
            Action::MakeReplacements {
                replacements,
                caret: CaretAfterReplacements::KeptInText,
                ..
            } => self.follow_platform_replacements(replacements, &changed),
            action if action.named() == Some(NamedAction::Undo) => {
                self.follow_undo(&changed);
                Vec::new()
            }
            action if writes_or_deletes(action) && !composing => {
                self.follow_text_input_change(before, &changed)
            }
            _ => {
                self.forget_typed_text_in(&changed);
                Vec::new()
            }
        };
        if !composing {
            let caret = self.caret_in_text();
            self.spelling.typed_text.follow_caret(caret);
        }
        for place in to_ask {
            self.ask_to_replace_typed(place);
        }
    }

    fn follow_undo(&mut self, changed: &[ChangedText]) {
        let [
            ChangedText {
                block,
                before: Some(before),
            },
        ] = changed
        else {
            self.forget_typed_text_in(changed);
            return;
        };
        let caret = self.caret_in_text().filter(|(held, _)| held == block);
        let text = self
            .loaded_block(*block)
            .map(|loaded| loaded.text().to_owned());
        if let (Some((_, caret)), Some(text)) = (caret, text) {
            self.spelling
                .typed_text
                .follow_undo(*block, caret, before, &text);
        } else {
            self.forget_typed_text_in(changed);
        }
    }

    fn corrects_text_just_typed(&self, replacements: &[Replacement]) -> bool {
        let [Replacement { over, .. }] = replacements else {
            return false;
        };
        let range = over.start.text_offset.get()..over.end.text_offset.get();
        self.spelling.typed_text.ends_with(over.start.block, &range)
    }

    fn follow_platform_replacements(
        &mut self,
        replacements: &[Replacement],
        changed: &[ChangedText],
    ) -> Vec<ReplaceablePlace> {
        let (Some(first), [only_changed]) = (replacements.first(), changed) else {
            self.forget_typed_text_in(changed);
            return Vec::new();
        };
        let text_before = only_changed.before.as_deref().unwrap_or_default();
        self.spelling.typed_text.follow_platform_replacements(
            first.over.start.block,
            text_before,
            replacements,
        )
    }

    fn follow_text_input_change(
        &mut self,
        before: &Watched,
        changed: &[ChangedText],
    ) -> Vec<ReplaceablePlace> {
        if changed.is_empty() {
            return Vec::new();
        }
        let followed = self
            .follow_change_in_one_block(before, changed)
            .or_else(|| self.follow_typed_line_break(before, changed));
        followed.unwrap_or_else(|| {
            self.forget_typed_text_in(changed);
            self.follow_text_typed_over_a_selection(&before.action)
        })
    }

    fn follow_change_in_one_block(
        &mut self,
        before: &Watched,
        changed: &[ChangedText],
    ) -> Option<Vec<ReplaceablePlace>> {
        let [
            ChangedText {
                block,
                before: Some(text_before),
            },
        ] = changed
        else {
            return None;
        };
        let (_, caret) = self.caret_in_text().filter(|(held, _)| held == block)?;
        let text = self.loaded_block(*block)?.text().to_owned();
        let (text_to_caret, text_after) = text.split_at_checked(caret)?;
        let end = text_before.strip_suffix(text_after)?.len();
        let start = match (&before.action, before.model.composition()) {
            (_, Some(composition)) if composition.block() == *block => {
                composition.in_shown_block().start
            }
            (Action::Type { over, .. }, None) if over.start.block == *block => {
                over.start.text_offset.get()
            }
            (Action::MakeReplacements { replacements, .. }, None) => {
                replacements.first()?.over.start.text_offset.get()
            }
            (_, None) => caret,
            _ => return None,
        };
        let same_before = text_before.get(..start) == text_to_caret.get(..start);
        if start > end || start > caret || !same_before {
            return None;
        }
        let to_ask = self.spelling.typed_text.follow_typed(&TypedChange {
            block: *block,
            replaced: start..end,
            text_replaced: &text_before[start..end],
            text_to_caret,
        });
        Some(to_ask.into_iter().collect())
    }

    fn follow_typed_line_break(
        &mut self,
        before: &Watched,
        changed: &[ChangedText],
    ) -> Option<Vec<ReplaceablePlace>> {
        let (next_block, caret) = self.caret_in_text()?;
        let (over, pieces) = match &before.action {
            Action::Type { over, text } => (*over, typed_pieces(text)),
            action if action.named() == Some(NamedAction::SplitBlock) => {
                let caret = before.model.text_selection()?.caret_position()?;
                let at_caret = TextRange {
                    start: caret,
                    end: caret,
                };
                (at_caret, vec![TypedPiece::LineBreak])
            }
            _ => return None,
        };
        let block = over.start.block;
        let is_made = |made: BlockId| {
            changed
                .iter()
                .any(|changed| changed.block == made && changed.before.is_none())
        };
        if !pieces.contains(&TypedPiece::LineBreak)
            || over.end.block != block
            || !is_made(next_block)
            || before.model.composition().is_some()
        {
            return None;
        }
        let text = self.loaded_block(block)?.text().to_owned();
        let next_text = self
            .loaded_block(next_block)?
            .text()
            .get(..caret)?
            .to_owned();
        let typed = &mut self.spelling.typed_text;
        let start = over.start.text_offset.get();
        let end = over.end.text_offset.get();
        let text_before = changed
            .iter()
            .find(|changed| changed.block == block)
            .and_then(|changed| changed.before.as_deref())
            .unwrap_or_default();
        let mut to_ask = Vec::new();
        if start < text.len() {
            typed.follow_typed(&TypedChange {
                block,
                replaced: start..end,
                text_replaced: text_before.get(start..end).unwrap_or_default(),
                text_to_caret: &text,
            });
        }
        to_ask.extend(typed.follow_line_break(block, &text, next_block));
        if !next_text.is_empty() {
            to_ask.extend(typed.follow_typed(&TypedChange {
                block: next_block,
                replaced: 0..0,
                text_replaced: "",
                text_to_caret: &next_text,
            }));
        }
        Some(to_ask)
    }

    fn follow_text_typed_over_a_selection(&mut self, action: &Action) -> Vec<ReplaceablePlace> {
        let Action::Type { text, .. } = action else {
            return Vec::new();
        };
        let pieces = typed_pieces(text);
        let (Some(TypedPiece::Text(typed)), Some((block, caret))) =
            (pieces.last(), self.caret_in_text())
        else {
            return Vec::new();
        };
        let text_to_caret = self
            .loaded_block(block)
            .and_then(|loaded| loaded.text().get(..caret))
            .filter(|text| text.ends_with(typed.as_str()))
            .map(str::to_owned);
        let Some(text_to_caret) = text_to_caret else {
            return Vec::new();
        };
        let start = caret - typed.len();
        let to_ask = self.spelling.typed_text.follow_typed(&TypedChange {
            block,
            replaced: start..start,
            text_replaced: "",
            text_to_caret: &text_to_caret,
        });
        to_ask.into_iter().collect()
    }

    fn ask_to_replace_typed(&mut self, place: ReplaceablePlace) {
        let StretchOfBlock { block, range } = place.stretch().clone();
        let Some(text) = self
            .loaded_block(block)
            .map(|loaded| loaded.text().to_owned())
        else {
            return;
        };
        let corrects_spelling = self
            .settings
            .spelling_in_effect()
            .is_some_and(|spelling| spelling.correct_spelling);
        let ignored = self.library.ignored_words();
        let corrected_words = if corrects_spelling {
            CorrectedWords::AllBut(ignored.possibly_written_in(&text[range.clone()]))
        } else {
            CorrectedWords::NoWord
        };
        let with_capitals = self.capitalizes_sentences() && !place.keeps_lower_case();
        let id = self.ask_for_service(ServiceRequest::ReplaceTyped {
            text,
            replaceable: range,
            corrected_words,
            with_capitals,
        });
        self.spelling.typed_text.keep_request(id, place);
    }

    pub(super) fn ask_again_by_the_switches_now(&mut self) {
        for place in self.spelling.typed_text.take_requests() {
            self.ask_to_replace_typed(place);
        }
    }

    pub(super) fn take_typed_text_replacements(
        &mut self,
        id: RequestId,
        result: &ServiceResult,
    ) -> bool {
        let Some(place) = self.spelling.typed_text.take_request(id) else {
            return false;
        };
        let ServiceResult::TypedReplaced(answered) = result else {
            return true;
        };
        if self.model.composition().is_some() {
            return true;
        }
        let Some(loaded) = self.loaded_block(place.block) else {
            return true;
        };
        let text = loaded.text();
        let position = |byte| {
            let text_offset = TextOffset::new(text, byte).ok()?;
            Some(TextPosition::new(place.block, text_offset))
        };
        let replacements: Vec<Replacement> = self
            .spelling
            .typed_text
            .replacements_to_make(&place, text, answered.clone())
            .into_iter()
            .filter_map(|made| {
                Some(Replacement {
                    over: TextRange {
                        start: position(made.range.start)?,
                        end: position(made.range.end)?,
                    },
                    text: made.text,
                })
            })
            .collect();
        if !replacements.is_empty() {
            let make = Action::MakeReplacements {
                replacements,
                caret: CaretAfterReplacements::KeptInText,
                known_to_text_input: false,
            };
            self.apply_action(make, self.last_event_time);
        }
        true
    }
}

const fn writes_or_deletes(action: &Action) -> bool {
    match action {
        Action::Type { .. }
        | Action::Compose { .. }
        | Action::EndComposing
        | Action::FinishComposing => true,
        _ => matches!(
            action.named(),
            Some(NamedAction::SplitBlock | NamedAction::Delete(_))
        ),
    }
}
