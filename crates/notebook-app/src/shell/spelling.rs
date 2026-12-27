use std::collections::{HashMap, HashSet};
use std::ops::Range;

use host_contract::{
    HostRequest, HostTime, RequestId, ServiceRequest, ServiceResult, SpellChecker,
};
use notebook_editor::TypedText;
use notebook_model::{BlockId, IgnoredWords, NoteBlock};
use notebook_settings::CapitalsInEffect;
use notebook_view::{NotebookView, PlacedBlock};

use super::NotebookShell;
use super::platform_replacements::ChangedText;
use super::spelling_menu::SpellingMenu;
use crate::carried_over_words::carried_over;
use crate::settings::{MOST_SPELLING_REQUESTS_UNANSWERED, SPELLING_PAUSE};

#[derive(Clone, Debug, Default)]
pub(super) struct Spelling {
    kept: HashMap<BlockId, KeptWords>,
    unanswered: Vec<UnansweredCheck>,
    text_changed_at: HashMap<BlockId, HostTime>,
    loaded_blocks_revision: Option<u64>,
    frame_advanced: bool,
    pub(super) menu: Option<SpellingMenu>,
    pub(super) typed_text: TypedText,
    pub(super) changed_texts: Vec<ChangedText>,
}

#[derive(Clone, Debug)]
struct KeptWords {
    text: String,
    misspelled: Vec<Range<usize>>,
    fresh: bool,
}

#[derive(Clone, Debug)]
struct UnansweredCheck {
    id: RequestId,
    block: BlockId,
    text: String,
}

impl Spelling {
    pub(super) const fn note_frame_advanced(&mut self) {
        self.frame_advanced = true;
    }

    fn answer_is_fresh(&self, block: BlockId) -> bool {
        self.kept.get(&block).is_some_and(|kept| kept.fresh)
    }

    fn is_asked_about(&self, block: BlockId, text: &str) -> bool {
        self.unanswered
            .iter()
            .any(|check| check.block == block && check.text == text)
    }

    fn pause_ends(&self, block: BlockId) -> Option<HostTime> {
        let changed_at = self.text_changed_at.get(&block)?;
        Some(HostTime(changed_at.0 + SPELLING_PAUSE))
    }
}

impl NotebookShell {
    pub(super) fn has_spell_checker(&self) -> bool {
        self.host_state
            .as_ref()
            .is_some_and(|state| state.abilities.spell_checker != SpellChecker::None)
    }

    pub(super) fn checks_spelling(&self) -> bool {
        self.has_spell_checker()
            && self
                .settings
                .spelling_in_effect()
                .is_some_and(|spelling| spelling.check_spelling)
    }

    pub(super) fn checker_finds_and_replaces(&self) -> bool {
        self.host_state
            .as_ref()
            .is_some_and(|state| state.abilities.spell_checker == SpellChecker::FindsAndReplaces)
    }

    pub(super) fn capitalizes_sentences(&self) -> bool {
        self.has_spell_checker()
            && self
                .settings
                .capitals_in_effect()
                .is_some_and(CapitalsInEffect::are_on)
    }

    pub(super) fn asks_about_typed_text(&self) -> bool {
        self.checker_finds_and_replaces()
            || (self.has_spell_checker()
                && self
                    .settings
                    .capitals_in_effect()
                    .is_some_and(CapitalsInEffect::person_chose_on))
    }

    pub(super) fn forget_typed_text(&mut self) {
        self.spelling.typed_text = TypedText::default();
        self.spelling.changed_texts.clear();
    }

    pub(super) fn underlined_words(&self, block: BlockId) -> Vec<Range<usize>> {
        self.spelling
            .kept
            .get(&block)
            .map_or_else(Vec::new, |kept| self.words_in_shown_text(block, kept))
    }

    pub(super) fn let_go_of_misspelled(&mut self, word: &str) {
        for kept in self.spelling.kept.values_mut() {
            let text = &kept.text;
            kept.misspelled.retain(|range| text[range.clone()] != *word);
            kept.fresh = false;
        }
        self.spelling.unanswered.clear();
    }

    pub(super) fn drop_underlines_of_ignored_words(&mut self) {
        let ignored = self.library.ignored_words();
        for kept in self.spelling.kept.values_mut() {
            leave_out_ignored(&mut kept.misspelled, &kept.text, ignored);
        }
    }

    pub(super) fn carry_misspelled_words_over(&mut self, put: &[NoteBlock]) {
        if !self.checks_spelling() {
            return;
        }
        for note_block in put {
            let block = note_block.block.id();
            let text = note_block.block.text();
            if let Some(kept) = self.spelling.kept.get_mut(&block) {
                if kept.text == text {
                    continue;
                }
                kept.misspelled = carried_over(&kept.misspelled, &kept.text, text);
                text.clone_into(&mut kept.text);
                kept.fresh = false;
            }
            self.spelling
                .text_changed_at
                .insert(block, self.last_event_time);
        }
    }

    pub(super) fn forget_spelling(&mut self) {
        self.spelling = Spelling::default();
        self.wakes.spelling_pause = None;
    }

    pub(super) fn forget_misspelled_words(&mut self) {
        self.spelling.kept.clear();
        self.spelling.unanswered.clear();
        self.spelling.text_changed_at.clear();
        self.wakes.spelling_pause = None;
        self.forget_spelling_menu();
    }

    pub(super) fn ask_about_spelling_near_viewport(&mut self) {
        if !std::mem::take(&mut self.spelling.frame_advanced) || !self.has_spell_checker() {
            return;
        }
        self.let_go_of_words_not_loaded();
        if !self.checks_spelling() {
            return;
        }
        let now = self.frame_time;
        self.spelling
            .text_changed_at
            .retain(|_, changed_at| changed_at.0 + SPELLING_PAUSE > now.0);
        let (blank, texts): (Vec<_>, Vec<_>) = self
            .unchecked_texts_near_viewport()
            .into_iter()
            .partition(|(_, text)| text.trim().is_empty());
        for (block, text) in blank {
            let kept = KeptWords {
                text,
                misspelled: Vec::new(),
                fresh: true,
            };
            self.spelling.kept.insert(block, kept);
        }
        self.wakes.spelling_pause = texts
            .iter()
            .filter_map(|(block, _)| self.spelling.pause_ends(*block))
            .min();
        for (block, text) in texts {
            if self.spelling.unanswered.len() >= MOST_SPELLING_REQUESTS_UNANSWERED {
                break;
            }
            if self.spelling.pause_ends(block).is_some() {
                continue;
            }
            let id =
                self.ask_for_service(ServiceRequest::FindMisspelledWords { text: text.clone() });
            self.spelling
                .unanswered
                .push(UnansweredCheck { id, block, text });
        }
    }

    fn unchecked_texts_near_viewport(&self) -> Vec<(BlockId, String)> {
        let Some(view) = self.view.as_ref() else {
            return Vec::new();
        };
        let composing = self
            .model
            .composition()
            .map(notebook_editor::Composition::block);
        let near: HashMap<BlockId, u64> = view
            .laid_out_blocks()
            .iter()
            .map(|placed| (placed.block, distance_from_viewport(view, placed)))
            .filter(|(block, distance)| {
                *distance <= u64::from(view.viewport_height())
                    && !self.spelling.answer_is_fresh(*block)
                    && composing != Some(*block)
            })
            .collect();
        if near.is_empty() {
            return Vec::new();
        }
        let mut texts: Vec<(u64, BlockId, &str)> = self
            .library
            .loaded_blocks()
            .iter()
            .filter_map(|note_block| {
                let block = note_block.block.id();
                let text = note_block.block.text();
                let distance = *near.get(&block)?;
                (!self.spelling.is_asked_about(block, text)).then_some((distance, block, text))
            })
            .collect();
        texts.sort_by_key(|(distance, _, _)| *distance);
        texts
            .into_iter()
            .map(|(_, block, text)| (block, text.to_owned()))
            .collect()
    }

    fn let_go_of_words_not_loaded(&mut self) {
        let revision = self.library.loaded_blocks_revision();
        if self.spelling.loaded_blocks_revision.replace(revision) == Some(revision) {
            return;
        }
        let loaded: HashSet<BlockId> = self
            .library
            .loaded_blocks()
            .iter()
            .map(|note_block| note_block.block.id())
            .collect();
        self.spelling.kept.retain(|block, _| loaded.contains(block));
        self.spelling
            .typed_text
            .forget_in(|block| !loaded.contains(&block));
    }

    pub(super) fn take_misspelled_words(&mut self, id: RequestId, result: &ServiceResult) -> bool {
        let asked_in_full = self.spelling.unanswered.len() >= MOST_SPELLING_REQUESTS_UNANSWERED;
        let Some(index) = self
            .spelling
            .unanswered
            .iter()
            .position(|check| check.id == id)
        else {
            return false;
        };
        let UnansweredCheck { block, text, .. } = self.spelling.unanswered.remove(index);
        let still_reads_so = self
            .loaded_block(block)
            .is_some_and(|loaded| loaded.text() == text);
        let may_be_drawn = self.blocks_that_may_be_drawn().contains(&block);
        let mut underlines_change = false;
        if still_reads_so {
            let mut misspelled = match result {
                ServiceResult::MisspelledWordsFound(words) => words.clone(),
                _ => Vec::new(),
            };
            leave_out_ignored(&mut misspelled, &text, self.library.ignored_words());
            let kept = KeptWords {
                text,
                misspelled,
                fresh: true,
            };
            underlines_change = self
                .spelling
                .kept
                .get(&block)
                .map_or(!kept.misspelled.is_empty(), |before| {
                    before.misspelled != kept.misspelled
                });
            self.spelling.kept.insert(block, kept);
        }
        if (underlines_change && may_be_drawn) || asked_in_full {
            self.requests.push(HostRequest::Frame);
        }
        true
    }

    pub(super) fn misspelled_words_to_draw(&self) -> Vec<(BlockId, Vec<Range<usize>>)> {
        if self.spelling.kept.is_empty() {
            return Vec::new();
        }
        self.blocks_that_may_be_drawn()
            .into_iter()
            .filter_map(|block| {
                let kept = self.spelling.kept.get(&block)?;
                if kept.misspelled.is_empty() {
                    return None;
                }
                let words = self.words_in_shown_text(block, kept);
                Some((block, words))
            })
            .collect()
    }

    fn blocks_that_may_be_drawn(&self) -> Vec<BlockId> {
        let moved = self.list_drag.frame.moved.iter().map(|moved| moved.block);
        let mut blocks: Vec<BlockId> = moved.collect();
        if let Some(view) = self.view.as_ref() {
            for placed in view.blocks_in_viewport() {
                if !blocks.contains(&placed.block) {
                    blocks.push(placed.block);
                }
            }
        }
        blocks
    }

    fn words_in_shown_text(&self, block: BlockId, kept: &KeptWords) -> Vec<Range<usize>> {
        let mut words = self
            .shown_composing_block()
            .filter(|shown| shown.id() == block)
            .map_or_else(
                || kept.misspelled.clone(),
                |shown| carried_over(&kept.misspelled, &kept.text, shown.text()),
            );
        if let Some(caret) = self.caret_being_typed_at(block) {
            words.retain(|word| !(word.start..=word.end).contains(&caret));
        }
        words
    }

    fn caret_being_typed_at(&self, block: BlockId) -> Option<usize> {
        if !self.model.window_focused() || !self.model.notebook_view_focused() {
            return None;
        }
        let caret = self.selection()?.caret_position()?;
        (caret.block == block).then(|| caret.text_offset.get())
    }
}

fn leave_out_ignored(misspelled: &mut Vec<Range<usize>>, text: &str, ignored: &IgnoredWords) {
    misspelled.retain(|word| !ignored.holds(&text[word.clone()]));
}

fn distance_from_viewport(view: &NotebookView, placed: &PlacedBlock) -> u64 {
    let above = view.viewport_offset().saturating_sub(placed.bottom());
    let below = placed.block_top.saturating_sub(view.viewport_bottom());
    above.max(below)
}
