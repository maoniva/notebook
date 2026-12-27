use std::collections::HashSet;

use interface_kit::{DescribesControls as _, Role};
use notebook_app::NotebookApp;
use notebook_model::NoteId;

use crate::script::devices_run::DevicesRun;
use crate::script::generated_undo_run::history::{
    Content, History, Seen, Selected, Timeline, selected_in,
};
use crate::script::generated_undo_run::schedule::{Doing, Entry, LibraryShape};
use crate::script::steps::read_step;
use crate::script::words::split_into_words;
use pressing::Press;

mod notes;
mod pressing;
mod writing;

const DEVICE_NAMES: [&str; 2] = ["A", "B"];

const DEVICE_WITH_UNDO: usize = 0;

const OTHER_DEVICE: usize = 1;

const PAUSE_THAT_ENDS_A_STEP_MS: u32 = 500;

const WAIT_FOR_A_SAVE_MS: u32 = 800;

const KEYS_THAT_SELECT_ALL_BEFORE_THE_BLOCK: [&str; 4] = [
    "press keys for move to line start",
    "press keys for extend selection to note start",
    "press keys for extend selection up",
    "press keys for extend selection to note start",
];

const PAUSES_MS: [u32; 6] = [100, 499, 500, 800, 1500, 3000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Burst {
    Typing,
    Deleting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Effect {
    Edits(Burst),
    EditsAlone,
    Moves,
    TakesNotesAway,
}

impl Effect {
    const fn edits(self) -> bool {
        matches!(self, Self::Edits(_) | Self::EditsAlone)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pointer {
    Click,
    Tap,
}

impl Pointer {
    const fn step(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Tap => "tap",
        }
    }
}

/// A generated undo run under way: the two devices, the script lines taken so far, and the states seen.
pub struct Acting {
    run: DevicesRun,
    pub lines: Vec<String>,
    first_line: usize,
    library_shape: LibraryShape,
    history: History,
    timeline: Timeline,
    notes: Vec<NoteId>,
    notes_once_written_in: HashSet<NoteId>,
    burst: Option<Burst>,
    typing_ms: u32,
    redo_count: usize,
    words_typed: u32,
    text_lost_the_focus: bool,
    start: Option<Content>,
}

impl Acting {
    pub fn new(run: DevicesRun, first_line: usize, library_shape: LibraryShape) -> Self {
        Self {
            run,
            lines: Vec::new(),
            first_line,
            library_shape,
            history: History::default(),
            timeline: Timeline::default(),
            notes: Vec::new(),
            notes_once_written_in: HashSet::new(),
            burst: None,
            typing_ms: 0,
            redo_count: 0,
            words_typed: 0,
            text_lost_the_focus: false,
            start: None,
        }
    }

    fn take(&mut self, text: &str) -> Result<(), String> {
        self.lines.push(text.to_owned());
        let line = self.first_line + self.lines.len();
        let words = split_into_words(text)?;
        let step = read_step(&words).unwrap_or_else(|| Err(format!("\"{text}\" is not a step")))?;
        self.run.take(line, text, &step)
    }

    fn input(&mut self, step: &str) -> Result<(), String> {
        self.input_on(DEVICE_WITH_UNDO, step)
    }

    fn input_on(&mut self, device: usize, step: &str) -> Result<(), String> {
        self.take(&format!("on {}: {step}", DEVICE_NAMES[device]))?;
        self.refresh(device)
    }

    fn refresh(&mut self, device: usize) -> Result<(), String> {
        self.take(&format!("on {}: refresh", DEVICE_NAMES[device]))
    }

    fn app(&self) -> &NotebookApp {
        self.run.device_app(DEVICE_WITH_UNDO)
    }

    fn describes(&self, device: usize, role: Role, label: &str) -> bool {
        let described = self.run.device_app(device).control_descriptions();
        (described.as_slice().iter()).any(|control| control.role == role && control.label == label)
    }

    fn loaded_text_holds(&self, text: &str) -> bool {
        self.app().with_loaded_run(|run| {
            run.blocks
                .iter()
                .any(|held| held.block.text().contains(text))
        })
    }

    fn selects_across_notes(&self) -> bool {
        let Some(selection) = self.app().selection() else {
            return false;
        };
        let selection = selection.text();
        let note_of = |block| self.app().with_loaded_run(|run| run.note_of(block));
        note_of(selection.anchor.block) != note_of(selection.head.block)
    }

    fn selects_text(&self) -> bool {
        (self.app().selection()).is_some_and(|selection| !selection.is_caret())
    }

    fn selected(&self) -> Option<Selected> {
        selected_in(self.app())
    }

    fn content(&mut self) -> Result<Content, String> {
        if let Some(loaded) = Content::loaded_in(self.app()) {
            return Ok(loaded);
        }
        self.wait(WAIT_FOR_A_SAVE_MS)?;
        self.saved_content()
    }

    fn saved_content(&self) -> Result<Content, String> {
        let rows = self.run.device_rows(DEVICE_WITH_UNDO)?;
        Content::saved_by(self.app(), &rows, &self.notes_once_written_in)
    }

    fn wait(&mut self, milliseconds: u32) -> Result<(), String> {
        self.input(&format!("wait {milliseconds} ms"))?;
        self.typing_ms += milliseconds;
        if milliseconds >= PAUSE_THAT_ENDS_A_STEP_MS {
            self.step_ends();
        }
        Ok(())
    }

    fn step_ends(&mut self) {
        self.timeline.step_ends();
        self.burst = None;
        self.typing_ms = 0;
    }

    fn act(&mut self, effect: Effect, text: &str) -> Result<(), String> {
        let selected_before = self.selected();
        if let Effect::Edits(burst) = effect
            && self.burst != Some(burst)
        {
            self.step_ends();
            self.burst = Some(burst);
        }
        self.input(text)?;
        let moved = self.selected() != selected_before;
        self.follow(effect, moved)
    }

    fn follow(&mut self, effect: Effect, moved: bool) -> Result<(), String> {
        let notes_went = self.follow_notes();
        let went_though_written_in =
            (notes_went.iter()).any(|note| self.notes_once_written_in.contains(note));
        if effect == Effect::Moves && went_though_written_in {
            return Err("a note that once held text went when the caret left it".to_owned());
        }
        let content = if self.library_shape == LibraryShape::WHOLLY_LOADED {
            Some(self.content()?)
        } else {
            None
        };
        if !effect.edits() && !notes_went.is_empty() {
            self.history.note_went_with_no_step();
            let seen_before = content.as_ref().is_some_and(|now| self.history.held(now));
            if !seen_before {
                self.history.was_cut();
            }
        }
        if !effect.edits() && moved {
            self.step_ends();
        }
        if let Some(content) = content {
            self.follow_content(effect, content);
        } else if effect.edits() {
            self.redo_count = 0;
        }
        Ok(())
    }

    fn follow_notes(&mut self) -> Vec<NoteId> {
        let summaries = self.app().notes();
        let written_in = summaries.iter().filter(|note| note.preview.is_some());
        self.notes_once_written_in
            .extend(written_in.map(|note| note.id));
        let notes = summaries.iter().map(|note| note.id).collect();
        let mut went = std::mem::replace(&mut self.notes, notes);
        went.retain(|note| !self.notes.contains(note));
        went
    }

    fn follow_content(&mut self, effect: Effect, content: Content) {
        if self.timeline.is_changed_by(&content) {
            self.redo_count = 0;
            if effect == Effect::EditsAlone {
                self.step_ends();
            }
            self.timeline.edited_to(content.clone());
            if effect == Effect::EditsAlone {
                self.step_ends();
            }
        }
        self.history.saw(Seen {
            content,
            selected: self.selected(),
        });
    }

    /// Opens the notebook on both devices, and keeps what it holds before anything is done.
    pub fn begin(&mut self) -> Result<(), String> {
        for device in DEVICE_NAMES {
            for step in [
                "refresh",
                "refresh",
                "wait 300 ms",
                "refresh",
                "window gains focus",
            ] {
                self.take(&format!("on {device}: {step}"))?;
            }
        }
        let start = self.content()?;
        self.timeline.start_at(start.clone());
        self.start = Some(start);
        self.follow(Effect::Moves, false)
    }

    pub fn take_last(&mut self, steps: &[String]) -> Result<(), String> {
        steps.iter().try_for_each(|step| self.take(step))
    }

    /// Does `entry`, as the lines a person, the platform, the network or another device would give it.
    pub fn act_out(&mut self, entry: Entry) -> Result<(), String> {
        let choice = usize::try_from(entry.choice).unwrap_or_default();
        match entry.doing {
            Doing::Pause => self.wait(PAUSES_MS[choice % PAUSES_MS.len()]),
            Doing::Scroll => self.scroll(choice),
            Doing::NewNote => self.make_note(),
            Doing::DeleteNote => self.delete_note(choice),
            Doing::OpenNote => self.open_note(choice),
            Doing::Undo => self.press_times(Press::Undo, choice),
            Doing::Redo => self.press_times(Press::Redo, choice),
            Doing::GetOwnPushBack => self.get_own_push_back(),
            Doing::OtherDeviceChanges => self.other_device_changes(choice),
            Doing::OtherDeviceDeletesAllBeforeANewBlock => {
                self.other_device_deletes_all_before_a_new_block()
            }
            Doing::Click => self.point(Pointer::Click, choice),
            Doing::Tap => self.point(Pointer::Tap, choice),
            Doing::InText(doing) => self.act_on_text(doing, choice),
        }
    }

    fn point(&mut self, pointer: Pointer, choice: usize) -> Result<(), String> {
        let (x, down) = (450 + 30 * (choice % 10), choice / 10);
        let y = 40 + down % (self.library_shape.app_area_height.min(1200) - 100);
        if pointer == Pointer::Click {
            self.step_ends();
        }
        self.act(Effect::Moves, &format!("{} at {x} {y}", pointer.step()))?;
        self.text_lost_the_focus = false;
        self.close_menu()
    }

    fn scroll(&mut self, choice: usize) -> Result<(), String> {
        let way = if choice.is_multiple_of(2) {
            "up"
        } else {
            "down"
        };
        let rounds = 1 + choice / 2 % 8;
        self.act(
            Effect::Moves,
            &format!("repeat {rounds} times, scroll 10 lines {way}, refresh"),
        )
    }
}
