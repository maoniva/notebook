use crate::script::generated_undo_run::acting::{Acting, DEVICE, WAIT_FOR_A_SAVE_MS};
use crate::script::generated_undo_run::history::{Content, Seen, Selected};
use crate::script::generated_undo_run::schedule::Place;

const MOST_PRESSES: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Undo,
    Redo,
}

impl Press {
    const fn name(self) -> &'static str {
        match self {
            Self::Undo => "Undo",
            Self::Redo => "Redo",
        }
    }

    const fn keys(self) -> &'static str {
        match self {
            Self::Undo => "press keys for undo",
            Self::Redo => "press keys for redo",
        }
    }
}

impl Acting {
    pub(super) fn press_times(&mut self, press: Press, choice: usize) -> Result<(), String> {
        for _ in 0..=choice % 4 {
            if !self.press(press)? {
                break;
            }
        }
        Ok(())
    }

    pub(super) fn press(&mut self, press: Press) -> Result<bool, String> {
        let failed = |why: String| format!("after {}, {why}", press.name());
        let before = self.seen()?;
        let caret_place_before = self.caret_place();
        self.input(press.keys())?;
        let taken = self.run.device_handled_input(DEVICE);
        let after = self.seen()?;
        self.notes = self.app().notes().iter().map(|note| note.id).collect();
        if !taken {
            return self.check_nothing_was_left(press, &before.content, &after.content);
        }
        let caret_moved = self.caret_place() != caret_place_before;
        if before == after && !caret_moved && !after.content.is_one_blank_note() {
            return Err(failed("the notebook holds what it held".to_owned()));
        }
        self.burst = None;
        self.typing_ms = 0;
        self.check_selection_is_held().map_err(failed)?;
        if before.content.is_one_blank_note() && after.content.holds_a_blank_note_among_others() {
            self.history.was_cut();
        }
        self.follow_press(press, after).map_err(failed)?;
        Ok(true)
    }

    fn caret_place(&self) -> Option<usize> {
        let caret = self.app().selection()?.head.block;
        (self.app())
            .with_loaded_run(|run| (run.blocks.iter()).position(|held| held.block.id() == caret))
    }

    pub(super) fn follow_press(&mut self, press: Press, reached: Seen) -> Result<(), String> {
        self.redo_count = match press {
            Press::Undo => self.redo_count + 1,
            Press::Redo => self.redo_count.saturating_sub(1),
        };
        if self.place != Place::WHOLLY_LOADED {
            return Ok(());
        }
        self.history.check_led_back_to(&reached)?;
        if press == Press::Undo {
            let only_one_step = self.timeline.undone_to(&reached.content);
            if self.history.is_whole() {
                only_one_step?;
            }
        } else {
            self.timeline.step_ends();
            self.timeline.edited_to(reached.content.clone());
            self.timeline.step_ends();
        }
        self.history.saw(reached);
        Ok(())
    }

    pub(super) fn check_nothing_was_left(
        &self,
        press: Press,
        before: &Content,
        after: &Content,
    ) -> Result<bool, String> {
        let name = press.name();
        if before != after {
            let difference = before.difference_from(after);
            return Err(format!(
                "{name} had no step to take, but changed the notebook: {difference}"
            ));
        }
        if !self.history.is_whole() {
            return Ok(false);
        }
        match press {
            Press::Undo => self.check_is_at_the_start(after).map(|()| false),
            Press::Redo if self.redo_count > 0 => Err(format!(
                "Redo had no step to take, but {} undone steps were never redone",
                self.redo_count
            )),
            Press::Redo => Ok(false),
        }
    }

    pub(super) fn check_is_at_the_start(&self, content: &Content) -> Result<(), String> {
        match &self.start {
            Some(start) if start != content => Err(format!(
                "with everything undone the notebook is not as it was at the start: {}",
                start.difference_from(content)
            )),
            _ => Ok(()),
        }
    }

    pub(super) fn check_selection_is_held(&self) -> Result<(), String> {
        let app = self.app();
        if app.notes().is_empty() {
            return Ok(());
        }
        let head = app.selection().map(|selection| selection.head.block);
        let caret_is_loaded = app
            .with_loaded_run(|run| (run.blocks.iter()).any(|held| Some(held.block.id()) == head));
        if caret_is_loaded {
            Ok(())
        } else {
            Err("the caret is in no loaded block".to_owned())
        }
    }

    pub(super) fn seen(&mut self) -> Result<Seen, String> {
        Ok(Seen {
            content: self.content()?,
            selected: self.selected(),
        })
    }

    pub(super) fn press_until_none_is_left(&mut self, press: Press) -> Result<Vec<Seen>, String> {
        let mut states = vec![self.seen()?];
        for _ in 0..MOST_PRESSES {
            if !self.press(press)? {
                return Ok(states);
            }
            states.push(self.seen()?);
        }
        Err(format!("{} never ran out of steps", press.name()))
    }

    /// Undoes everything and redoes everything, twice, checks that each way goes through the same states, and then
    /// that the notebook takes typing, saves and opens again as it was.
    pub fn undo_and_redo_everything(&mut self) -> Result<(), String> {
        self.step_ends();
        let end = self.press_until_none_is_left(Press::Undo)?;
        let redone = self.press_until_none_is_left(Press::Redo)?;
        self.check_goes_back_through(&end, &redone, "Redo")?;
        let undone = self.press_until_none_is_left(Press::Undo)?;
        self.check_goes_back_through(&redone, &undone, "Undo")?;
        check_selects_the_same(&end, &undone[undone.len() - end.len()..], "Undo")?;
        let redone_again = self.press_until_none_is_left(Press::Redo)?;
        self.check_goes_back_through(&undone, &redone_again, "Redo")?;
        check_selects_the_same(&redone, &redone_again, "Redo")?;
        if self.give_text_the_focus()? {
            self.type_word()?;
        }
        self.check_a_launch_changes_nothing()
    }

    pub(super) fn check_goes_back_through(
        &self,
        there: &[Seen],
        back: &[Seen],
        way: &str,
    ) -> Result<(), String> {
        if back.len() < there.len() {
            let (there, back) = (there.len(), back.len());
            return Err(format!(
                "{way} led through {back} states, and not back through all {there}"
            ));
        }
        let alike = |expected: &Content, held: &Content| {
            expected == held
                || (!self.history.is_whole()
                    && expected.without_blank_notes() == held.without_blank_notes())
        };
        let differing = (0..)
            .zip(there.iter().rev().zip(back))
            .find(|(_, (expected, held))| !alike(&expected.content, &held.content));
        differing.map_or(Ok(()), |(press, (expected, held))| {
            let difference = expected.content.difference_from(&held.content);
            Err(format!("{way} {press} did not lead back: {difference}"))
        })
    }

    pub(super) fn check_a_launch_changes_nothing(&mut self) -> Result<(), String> {
        let held = self.content()?;
        self.wait(WAIT_FOR_A_SAVE_MS)?;
        let saved = Content::saved_by(self.app(), &self.run.device_rows(DEVICE)?)?;
        if held != saved {
            let difference = held.difference_from(&saved);
            return Err(format!(
                "the library file holds something else: {difference}"
            ));
        }
        for step in ["launch again", "refresh", "wait 400 ms"] {
            self.input(step)?;
        }
        let opened = self.content()?;
        if held != opened {
            let difference = held.difference_from(&opened);
            return Err(format!("launched again, {difference}"));
        }
        self.input_on_other_device("wait 400 ms")?;
        self.run.finish()
    }
}

fn check_selects_the_same(first: &[Seen], again: &[Seen], way: &str) -> Result<(), String> {
    let is_head_of = |caret: Option<Selected>, selected: Option<Selected>| {
        (caret.zip(selected))
            .is_some_and(|((anchor, head), (_, other_head))| anchor == head && head == other_head)
    };
    let differing = (1..)
        .zip(first.iter().zip(again).skip(1))
        .filter(|(_, (first, again))| first.content == again.content)
        .find(|(_, (first, again))| {
            first.selected != again.selected
                && !is_head_of(first.selected, again.selected)
                && !is_head_of(again.selected, first.selected)
        });
    differing.map_or(Ok(()), |(press, (first, again))| {
        Err(format!(
            "{way} {press} selected {:?} the first time and {:?} the second",
            first.selected, again.selected
        ))
    })
}
