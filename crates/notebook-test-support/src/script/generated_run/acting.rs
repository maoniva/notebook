use interface_kit::{ControlDescription, ControlState, DescribesControls, Role};
use notebook_app::NotebookApp;

use crate::script::devices_run::DevicesRun;
use crate::script::generated_run::owed_text::OwedText;
use crate::script::generated_run::schedule::{Doing, Entry};
use crate::script::steps::read_step;
use crate::script::words::split_into_words;

/// The names of the devices, in order.
pub const DEVICE_NAMES: [&str; 4] = ["A", "B", "C", "D"];

const TIME_BEFORE_AN_EDIT_MS: u32 = 50;
const ABOVE_AN_UNDERLINE: f32 = 8.0;

const MOST_LIVE_NOTES: usize = 6;
const MOST_NOTEBOOKS: usize = 4;
const NOTEBOOK_NAMES: [&str; 4] = ["Travel", "Work", "travel", "Home"];
const NOTEBOOK_SWITCHER_ACTIONS: [&str; 3] =
    ["New Notebook…", "Rename Notebook…", "Delete Notebook…"];
const MISSPELLED_WORDS: [&str; 4] = ["recieve", "teh", "Teh", "anothr"];
const CARET_MOVES: [&str; 6] = [
    "move up",
    "move down",
    "move to note end",
    "move to note start",
    "move to line end",
    "move word left",
];

/// A generated run under way: the devices, the script lines taken so far, and the text and
/// the ignored words owed at the end.
pub struct Acting {
    run: DevicesRun,
    pub lines: Vec<String>,
    first_line: usize,
    pub owed: OwedText,
    ignored: Vec<&'static str>,
    typed: u32,
}

#[derive(Clone, Copy)]
enum Seen {
    Loaded,
    LiveRows,
    EveryRow,
}

impl Acting {
    pub fn new(run: DevicesRun, first_line: usize) -> Self {
        Self {
            run,
            lines: Vec::new(),
            first_line,
            owed: OwedText::default(),
            ignored: Vec::new(),
            typed: 0,
        }
    }

    /// Takes the script line `text`, keeping it among the lines taken.
    pub fn take(&mut self, text: &str) -> Result<(), String> {
        self.lines.push(text.to_owned());
        let line = self.first_line + self.lines.len();
        let words = split_into_words(text)?;
        let step = read_step(&words).unwrap_or_else(|| Err(format!("\"{text}\" is not a step")))?;
        self.run.take(line, text, &step)
    }

    fn on(&mut self, device: usize, step: &str) -> Result<(), String> {
        self.take(&format!("on {}: {step}", DEVICE_NAMES[device]))
    }

    fn input(&mut self, device: usize, step: &str) -> Result<(), String> {
        self.on(device, step)?;
        self.on(device, "refresh")
    }

    fn app(&self, device: usize) -> &NotebookApp {
        self.run.device_app(device)
    }

    fn described(&self, device: usize) -> Vec<ControlDescription> {
        self.app(device).control_descriptions().as_slice().to_vec()
    }

    fn describes(&self, device: usize, role: Role, label: &str) -> bool {
        self.described(device)
            .iter()
            .any(|control| control.role == role && control.label == label)
    }

    fn is_on(&self, device: usize, role: Role, label: &str) -> bool {
        self.described(device).iter().any(|control| {
            control.role == role
                && control.label == label
                && control.states.contains(ControlState::On)
        })
    }

    fn seen(&self, device: usize, seen: Seen) -> Result<String, String> {
        let loaded = self.app(device).with_loaded_run(|run| {
            run.blocks
                .iter()
                .map(|block| block.block.text().to_owned())
                .collect::<Vec<_>>()
                .join("\n")
        });
        let rows = match seen {
            Seen::Loaded => return Ok(loaded),
            Seen::LiveRows => self.run.device_rows(device)?.live_text(),
            Seen::EveryRow => self.run.device_rows(device)?.every_text(),
        };
        Ok(format!("{loaded}\n{rows}"))
    }

    /// Does `entry`, as the lines a person, the network or the server would give it.
    pub fn act(&mut self, entry: Entry) -> Result<(), String> {
        let device = entry.device;
        let choice = entry.choice as usize;
        match entry.doing {
            Doing::Type => self.type_text(device),
            Doing::Return => self.edit(device, "press key return"),
            Doing::Backspace => self.edit(device, "press key backspace"),
            Doing::MoveCaret => self.input(
                device,
                &format!("press keys for {}", CARET_MOVES[choice % CARET_MOVES.len()]),
            ),
            Doing::MoveBlock => {
                let way = if choice.is_multiple_of(2) {
                    "up"
                } else {
                    "down"
                };
                self.input(device, &format!("press keys for move blocks {way}"))
            }
            Doing::NewNote => {
                if self.app(device).notes().len() >= MOST_LIVE_NOTES {
                    return Ok(());
                }
                self.input(device, "press keys for new note")
            }
            Doing::OpenNote => self.open_note(device, choice),
            Doing::MoveNoteToRecentlyDeleted => self.move_note_to_recently_deleted(device, choice),
            Doing::Restore => self.in_recently_deleted(device, choice, ("Restore", None)),
            Doing::DeleteForGood => self.in_recently_deleted(
                device,
                choice,
                ("Delete Permanently", Some("Delete Permanently")),
            ),
            Doing::RenameNotebook => self.name_notebook(device, choice, "Rename Notebook…"),
            Doing::MakeNotebook => self.name_notebook(device, choice, "New Notebook…"),
            Doing::SwitchNotebook => self.switch_notebook(device, choice),
            Doing::IgnoreWord => self.ignore_word(device, choice),
            Doing::Save => self.on(device, "wait 800 ms"),
            Doing::Sync => self.sync(device, ""),
            Doing::SyncLosingThePushReply => self.sync(device, " losing its push reply"),
            Doing::SyncLosingTheFirstReply => {
                self.take("server loses the next reply")?;
                self.sync(device, "")
            }
            Doing::SyncCrashingBeforeBases => {
                self.on(device, "wait 800 ms")?;
                self.sync(device, " and crash before its bases are stored")
            }
        }
    }

    fn sync(&mut self, device: usize, how: &str) -> Result<(), String> {
        self.take(&format!("sync {}{how}", DEVICE_NAMES[device]))?;
        self.on(device, "refresh")
    }

    fn type_text(&mut self, device: usize) -> Result<(), String> {
        self.typed += 1;
        let token = format!("{}{}.", DEVICE_NAMES[device].to_lowercase(), self.typed);
        self.edit(device, &format!("type \" {token}\""))?;
        if self.seen(device, Seen::Loaded)?.contains(&token) {
            self.owed.typed(token);
        }
        Ok(())
    }

    fn ignore_word(&mut self, device: usize, choice: usize) -> Result<(), String> {
        let word = MISSPELLED_WORDS[choice % MISSPELLED_WORDS.len()];
        self.edit(device, &format!("type \" {word} \""))?;
        self.on(device, "wait 300 ms")?;
        self.on(device, "refresh")?;
        self.on(device, "refresh")?;
        let Some(drawn) = (self.run.device_underlined_words(device))
            .into_iter()
            .find(|drawn| drawn.text == word)
        else {
            return Ok(());
        };
        let x = (drawn.left_top.x + drawn.width / 2.0).round();
        let y = (drawn.left_top.y - ABOVE_AN_UNDERLINE).round();
        self.input(device, &format!("right click at {x} {y}"))?;
        self.input(device, "clipboard answers")?;
        if !self.describes(device, Role::MenuItem, "Ignore Spelling") {
            return self.input(device, "press key escape");
        }
        self.input(device, "click menu item \"Ignore Spelling\"")?;
        if !self.ignored.contains(&word) {
            self.ignored.push(word);
        }
        Ok(())
    }

    fn edit(&mut self, device: usize, step: &str) -> Result<(), String> {
        self.on(device, &format!("wait {TIME_BEFORE_AN_EDIT_MS} ms"))?;
        self.removing(device, Seen::Loaded, |acting| acting.input(device, step))
    }

    fn removing(
        &mut self,
        device: usize,
        seen: Seen,
        act: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        let before = self.seen(device, seen)?;
        act(self)?;
        let after = self.seen(device, seen)?;
        self.owed.removed_where_seen(&before, &after);
        Ok(())
    }

    fn open_note(&mut self, device: usize, choice: usize) -> Result<(), String> {
        let notes = self.app(device).notes().len();
        if notes == 0 {
            return Ok(());
        }
        self.input(device, &format!("click list row {}", choice % notes + 1))?;
        self.input(device, "press keys for move to note end")
    }

    fn move_note_to_recently_deleted(
        &mut self,
        device: usize,
        choice: usize,
    ) -> Result<(), String> {
        let notes = self.app(device).notes().len();
        if notes == 0 {
            return Ok(());
        }
        self.on(device, "wait 800 ms")?;
        self.removing(device, Seen::LiveRows, |acting| {
            acting.input(
                device,
                &format!("right click list row {}", choice % notes + 1),
            )?;
            if !acting.describes(device, Role::MenuItem, "Delete") {
                return acting.input(device, "press key escape");
            }
            acting.input(device, "click menu item \"Delete\"")?;
            if acting.describes(device, Role::Button, "Delete") {
                acting.input(device, "click button \"Delete\"")?;
            }
            acting.on(device, "wait 800 ms")
        })
    }

    fn in_recently_deleted(
        &mut self,
        device: usize,
        choice: usize,
        (button, confirm): (&str, Option<&str>),
    ) -> Result<(), String> {
        self.on(device, "wait 800 ms")?;
        self.removing(device, Seen::EveryRow, |acting| {
            acting.input(device, "click menu button \"Note List Filter\"")?;
            acting.input(device, "click menu item \"Recently Deleted\"")?;
            let rows = acting
                .described(device)
                .iter()
                .filter(|control| control.role == Role::ListRow)
                .count();
            if rows > 0 {
                acting.input(
                    device,
                    &format!(
                        "click button \"{button}\" in list row {}",
                        choice % rows + 1
                    ),
                )?;
                if let Some(confirm) = confirm {
                    acting.input(device, &format!("click button \"{confirm}\""))?;
                }
            }
            acting.input(device, "click menu button \"Note List Filter\"")?;
            if acting.is_on(device, Role::MenuItem, "Recently Deleted") {
                acting.input(device, "click menu item \"Recently Deleted\"")?;
            } else {
                acting.input(device, "press key escape")?;
            }
            acting.on(device, "wait 800 ms")
        })
    }

    fn open_notebook_switcher(&mut self, device: usize) -> Result<Vec<String>, String> {
        let current = self
            .app(device)
            .notebook_name()
            .ok_or("no notebook is open")?;
        self.input(device, &format!("click menu button \"{current}\""))?;
        Ok(self
            .described(device)
            .iter()
            .filter(|control| {
                control.role == Role::MenuItem
                    && !NOTEBOOK_SWITCHER_ACTIONS.contains(&control.label.as_str())
            })
            .map(|control| control.label.clone())
            .collect())
    }

    fn name_notebook(&mut self, device: usize, choice: usize, item: &str) -> Result<(), String> {
        let notebooks = self.open_notebook_switcher(device)?;
        if item == "New Notebook…" && notebooks.len() >= MOST_NOTEBOOKS {
            return self.input(device, "press key escape");
        }
        self.input(device, &format!("click menu item \"{item}\""))?;
        let name = NOTEBOOK_NAMES[choice % NOTEBOOK_NAMES.len()];
        self.on(device, &format!("type \"{name}\""))?;
        self.input(device, "press key return")?;
        if self
            .described(device)
            .iter()
            .any(|control| control.role == Role::Dialog)
        {
            self.input(device, "press key escape")?;
        }
        Ok(())
    }

    fn switch_notebook(&mut self, device: usize, choice: usize) -> Result<(), String> {
        let current = self.app(device).notebook_name();
        let others: Vec<String> = self
            .open_notebook_switcher(device)?
            .into_iter()
            .filter(|name| Some(name) != current.as_ref())
            .collect();
        if others.is_empty() {
            return self.input(device, "press key escape");
        }
        let chosen = &others[choice % others.len()];
        self.input(device, &format!("click menu item \"{chosen}\""))
    }

    /// Syncs every device until nothing is new, and checks every library.
    pub fn settle_and_check(
        &mut self,
        devices: usize,
        last_steps: &[String],
    ) -> Result<(), String> {
        for device in 0..devices {
            self.on(device, "wait 800 ms")?;
        }
        self.take("sync all")?;
        for check in [
            "expect every device syncs twice with nothing new",
            "expect every library holds the same rows",
            "expect every live note holds a block",
            "expect unique order keys and notebook names",
        ] {
            self.take(check)?;
        }
        for token in self.owed.tokens() {
            self.take(&format!(
                "expect every library holds text \"{token}\" in a live note"
            ))?;
        }
        for word in self.ignored.clone() {
            self.take(&format!("expect every library ignores \"{word}\""))?;
        }
        for step in last_steps {
            self.take(step)?;
        }
        for device in 0..devices {
            self.on(device, "wait 400 ms")?;
            self.on(device, "refresh")?;
        }
        self.run.finish()
    }
}
