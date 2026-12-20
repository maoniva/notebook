use interface_kit::{DescribesControls as _, Role};

use crate::script::generated_undo_run::acting::{
    Acting, DEVICE, Effect, KEYS_THAT_SELECT_ALL_BEFORE_THE_BLOCK, Press, WAIT_FOR_A_SAVE_MS,
};

const OTHER_DEVICE: usize = 1;

const MOST_NOTES: usize = 9;

impl Acting {
    pub(super) fn rows_in_sight(&self, device: usize) -> Vec<(usize, bool)> {
        let described = self.run.device_app(device).control_descriptions();
        (described.as_slice().iter())
            .filter(|control| control.role == Role::ListRow && control.rect.size.height > 10.0)
            .filter_map(|row| Some((row.place_in_set?.number, row.label == "New Note")))
            .collect()
    }

    pub(super) fn make_note(&mut self) -> Result<(), String> {
        if self.notes.len() >= MOST_NOTES {
            return Ok(());
        }
        self.act(Effect::EditsAlone, "press keys for new note")?;
        self.text_lost_the_focus = false;
        Ok(())
    }

    pub(super) fn open_note(&mut self, choice: usize) -> Result<(), String> {
        let Some((row, _)) = one_of(&self.rows_in_sight(DEVICE), choice) else {
            return Ok(());
        };
        self.step_ends();
        self.act(Effect::Moves, &format!("click list row {row}"))?;
        self.point("click", choice)
    }

    pub(super) fn delete_note(&mut self, choice: usize) -> Result<(), String> {
        let Some((row, blank)) = one_of(&self.rows_in_sight(DEVICE), choice) else {
            return Ok(());
        };
        self.input(&format!("right click list row {row}"))?;
        if !self.describes(DEVICE, Role::MenuItem, "Delete") {
            return self.close_menu();
        }
        self.text_lost_the_focus = true;
        self.step_ends();
        let effect = if blank {
            Effect::Moves
        } else {
            Effect::EditsAlone
        };
        self.act(effect, "click menu item \"Delete\"")?;
        if self.describes(DEVICE, Role::Button, "Delete") {
            self.act(effect, "click button \"Delete\"")?;
        }
        Ok(())
    }

    pub(super) fn get_own_push_back(&mut self) -> Result<(), String> {
        self.wait(WAIT_FOR_A_SAVE_MS)?;
        self.take("sync A losing its push reply")?;
        self.take("sync A")?;
        self.act(Effect::Moves, "refresh")
    }

    pub(super) fn other_device_changes(&mut self, choice: usize) -> Result<(), String> {
        self.wait(WAIT_FOR_A_SAVE_MS)?;
        self.take("sync all")?;
        self.take("on B: refresh")?;
        let notes = self.run.device_app(OTHER_DEVICE).notes().len();
        let Some((row, _)) = one_of(&self.rows_in_sight(OTHER_DEVICE), choice) else {
            return Ok(());
        };
        self.input_on_other_device(&format!("click list row {row}"))?;
        match choice / MOST_NOTES % 4 {
            0 => {
                self.input_on_other_device("press keys for move to note end")?;
                self.input_on_other_device("type \" from B\"")?;
            }
            1 => {
                let lines = 1 + choice / 40 % 12;
                self.input_on_other_device("press keys for move to note start")?;
                self.input_on_other_device(&format!(
                    "repeat {lines} times, press keys for extend selection down"
                ))?;
                self.input_on_other_device("press keys for delete backward")?;
            }
            2 if notes < MOST_NOTES => {
                self.input_on_other_device("press keys for new note")?;
                self.input_on_other_device("type \"Made on B\"")?;
            }
            _ => self.delete_note_on_other_device(row)?,
        }
        self.take_in_other_device_s_change()
    }

    pub(super) fn other_device_deletes_all_before_a_new_block(&mut self) -> Result<(), String> {
        if !self.give_text_the_focus()? {
            return Ok(());
        }
        self.act(Effect::Moves, "press keys for move to notebook end")?;
        self.add_block()?;
        self.wait(WAIT_FOR_A_SAVE_MS)?;
        self.take("sync all")?;
        self.take("on B: refresh")?;
        self.input_on_other_device("press keys for move to notebook end")?;
        for keys in KEYS_THAT_SELECT_ALL_BEFORE_THE_BLOCK {
            self.input_on_other_device(keys)?;
        }
        self.input_on_other_device("press keys for delete backward")?;
        self.take_in_other_device_s_change()?;
        self.press(Press::Undo).map(|_| ())
    }

    fn take_in_other_device_s_change(&mut self) -> Result<(), String> {
        self.input_on_other_device("wait 800 ms")?;
        self.take("sync all")?;
        self.history.was_cut();
        self.act(Effect::Moves, "refresh")?;
        let content = self.content()?;
        self.timeline.start_at(content);
        Ok(())
    }

    pub(super) fn delete_note_on_other_device(&mut self, row: usize) -> Result<(), String> {
        if !(self.rows_in_sight(OTHER_DEVICE).iter()).any(|(shown, _)| *shown == row) {
            return Ok(());
        }
        self.input_on_other_device(&format!("right click list row {row}"))?;
        for (role, step) in [
            (Role::MenuItem, "click menu item \"Delete\""),
            (Role::Button, "click button \"Delete\""),
        ] {
            if self.describes(OTHER_DEVICE, role, "Delete") {
                self.input_on_other_device(step)?;
            }
        }
        self.input_on_other_device("press key escape")
    }

    pub(super) fn input_on_other_device(&mut self, step: &str) -> Result<(), String> {
        self.take(&format!("on B: {step}"))?;
        self.take("on B: refresh")
    }

    pub(super) fn close_menu(&mut self) -> Result<(), String> {
        let described = self.app().control_descriptions();
        let shows = |role| (described.as_slice().iter()).any(|control| control.role == role);
        if shows(Role::Menu) || shows(Role::Dialog) {
            return self.act(Effect::Moves, "press key escape");
        }
        Ok(())
    }
}

fn one_of<T: Copy>(shown: &[T], choice: usize) -> Option<T> {
    choice.checked_rem(shown.len()).map(|place| shown[place])
}
