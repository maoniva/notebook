use std::path::Path;

use notebook_model::{NotebookId, NotebookSummary, SyncedEntry, Time};
use notebook_settings::{
    SettingChange, SettingWrites, Settings, SettingsDeviceFacts, SettingsHolder, SettingsPlatform,
};
use notebook_store::Save;

use super::ScriptRun;
use super::library_file::read_library_file;
use crate::generated_library::write_library_file;
use crate::script::Failure;
use crate::script::scene::{HostKind, Scene, SettingLine, StoredBySettingLine};
use crate::script::setting_steps::{
    NamedHolder, SettingExpectation, holder_words, synced_words, value_words,
};

/// Stores what the scene's `setting` lines for `device` say in its library file at `path`, in their order, each as
/// the change the app would make.
pub fn store_setting_lines(
    scene: &Scene,
    device: Option<&str>,
    host: HostKind,
    path: &Path,
) -> Result<(), Failure> {
    let mut lines = scene
        .settings
        .iter()
        .filter(|line| line.device.as_deref() == device)
        .peekable();
    let Some(first) = lines.peek() else {
        return Ok(());
    };
    let first_line = first.line;
    let failure = |message: String| Failure {
        line: first_line,
        message,
    };
    let content = read_library_file(path).map_err(failure)?;
    let state = scene.host_state(host);
    let facts = SettingsDeviceFacts {
        settings_platform: SettingsPlatform::new(state.abilities.settings_platform),
        body_text_size: state.preferences.body_text_size,
        replaces_misspelled_words: state.preferences.replaces_misspelled_words,
        capitalizes_sentences: state.preferences.capitalizes_sentences,
    };
    let mut settings = Settings::from_stored(content.settings, facts);
    let mut writes = SettingWrites::default();
    for line in lines {
        let written = change_of_line(line, &content.notebooks, &mut settings, scene.launched_at)
            .map_err(|message| Failure {
                line: line.line,
                message,
            })?;
        writes.synced.extend(written.synced);
        writes.device.extend(written.device);
        writes.kept_on_device.extend(written.kept_on_device);
    }
    let save = Save {
        settings: writes,
        ..Save::default()
    };
    write_library_file(save, path)
        .map_err(|error| failure(format!("the settings cannot be stored: {error}")))
}

fn change_of_line(
    line: &SettingLine,
    notebooks: &[NotebookSummary],
    settings: &mut Settings,
    launched_at: Time,
) -> Result<SettingWrites, String> {
    let setting = line.setting;
    let (change, changed) = match &line.stored {
        StoredBySettingLine::KeptOnThisDevice => (
            SettingChange::KeepOnThisDevice {
                setting,
                kept: true,
            },
            None,
        ),
        StoredBySettingLine::Value {
            holder,
            value,
            changed,
        } => {
            let holder = match holder {
                NamedHolder::Library => SettingsHolder::Library,
                NamedHolder::Notebook(name) => SettingsHolder::Notebook(
                    notebook_named(name, notebooks)
                        .ok_or_else(|| format!("the library holds no notebook \"{name}\""))?,
                ),
            };
            let change = value
                .clone()
                .map_or(SettingChange::Clear { holder, setting }, |value| {
                    SettingChange::Set {
                        holder,
                        setting,
                        value,
                        settled: true,
                    }
                });
            (change, *changed)
        }
    };
    let writes = settings.change(change, changed.unwrap_or(launched_at));
    if writes.is_empty() {
        return Err(format!(
            "the line stores nothing: the library file holds it already, or {} cannot be held so",
            setting.name()
        ));
    }
    if changed.is_some() && writes.synced.is_empty() {
        return Err(format!(
            "{} is stored as a device value, which holds no time it changed at",
            setting.name()
        ));
    }
    Ok(writes)
}

fn notebook_named(name: &str, notebooks: &[NotebookSummary]) -> Option<NotebookId> {
    notebooks
        .iter()
        .find(|notebook| notebook.name == name)
        .map(|notebook| notebook.id)
}

impl ScriptRun {
    pub(super) fn check_setting(&self, expectation: &SettingExpectation) -> Result<(), String> {
        match expectation {
            SettingExpectation::InEffect { setting, value } => {
                let in_effect = self
                    .host
                    .app()
                    .setting_in_effect(setting)
                    .ok_or("the app holds no settings yet")?;
                same_value(
                    &format!("the setting {}", setting.name()),
                    &value_words(Some(value)),
                    &value_words(Some(&in_effect)),
                )
            }
            SettingExpectation::OfTheLibrary { setting, value } => same_value(
                &format!("the library's setting {}", setting.name()),
                &value_words(value.as_ref()),
                &value_words(self.host.app().library_setting(setting).as_ref()),
            ),
            SettingExpectation::Synced { holder, entries } => self.check_synced(holder, entries),
        }
    }

    fn check_synced(&self, named: &NamedHolder, expected: &[SyncedEntry]) -> Result<(), String> {
        let content = read_library_file(&self.library_path)?;
        let holder = match named {
            NamedHolder::Library => SettingsHolder::Library,
            NamedHolder::Notebook(name) => SettingsHolder::Notebook(
                notebook_named(name, &content.notebooks)
                    .or_else(|| self.names.notebook_named_at_launch(name))
                    .ok_or_else(|| format!("the library has held no notebook \"{name}\""))?,
            ),
        };
        let held: Vec<SyncedEntry> = content
            .settings
            .synced
            .into_iter()
            .filter(|row| row.holder == holder)
            .map(|row| row.entry)
            .collect();
        same_value(
            &format!("the synced settings of the {}", holder_words(named)),
            &synced_words(expected),
            &synced_words(&held),
        )
    }
}

fn same_value(what: &str, expected: &str, found: &str) -> Result<(), String> {
    if expected == found {
        Ok(())
    } else {
        Err(format!("expected {what} {expected}, but found {found}"))
    }
}
