use host_contract::{Appearance, AppearanceAsked};
use notebook_model::{SettingValue, SyncedEntry, Time};
use notebook_settings::{Setting, appearance_setting_named};

use crate::script::block_lines::quoted;
use crate::script::launch_time::{utc_time, utc_words};
use crate::script::steps::{Expectation, ReadStep, Step};
use crate::script::words::Values;

/// The steps about the settings, read beside the others.
pub const SETTING_STEPS: &[(&str, ReadStep)] = &[
    ("expect setting", |values| {
        Ok(expect(SettingExpectation::InEffect {
            setting: read_setting(values)?,
            value: read_value(values)?,
        }))
    }),
    ("expect library setting", |values| {
        Ok(expect(SettingExpectation::OfTheLibrary {
            setting: read_setting(values)?,
            value: read_value_or_cleared(values)?,
        }))
    }),
    ("expect synced settings", |values| {
        let holder = read_holder_before_colon(values)?;
        let entries = values.list(read_synced_entry)?;
        Ok(expect(SettingExpectation::Synced { holder, entries }))
    }),
    ("expect no synced settings", |values| {
        Ok(expect(SettingExpectation::Synced {
            holder: read_holder(values)?,
            entries: Vec::new(),
        }))
    }),
];

const fn expect(expectation: SettingExpectation) -> Step {
    Step::Expect(Expectation::Setting(expectation))
}

/// An expectation about the settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingExpectation {
    /// The value in effect in the current notebook.
    InEffect {
        setting: &'static Setting,
        value: SettingValue,
    },
    /// The library's own value, or none.
    OfTheLibrary {
        setting: &'static Setting,
        value: Option<SettingValue>,
    },
    /// Every synced value the library file holds of a holder.
    Synced {
        holder: NamedHolder,
        entries: Vec<SyncedEntry>,
    },
}

/// What a setting's value belongs to, in a script's words: the library, or a notebook by its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NamedHolder {
    Library,
    Notebook(String),
}

pub fn read_setting(values: &mut Values<'_>) -> Result<&'static Setting, String> {
    let name = values.word("a setting's name, such as text_size")?;
    appearance_setting_named(&name.text)
        .filter(|_| !name.quoted)
        .ok_or_else(|| format!("there is no setting named \"{}\"", name.text))
}

fn read_value(values: &mut Values<'_>) -> Result<SettingValue, String> {
    if values.peek().is_some_and(|word| word.quoted) {
        return Ok(SettingValue::Text(quoted(values)?));
    }
    Ok(SettingValue::Number(values.number(
        "a setting's value, a whole number or text in quotes",
    )?))
}

/// Reads a setting's value, or none for the bare word `cleared`.
pub fn read_value_or_cleared(values: &mut Values<'_>) -> Result<Option<SettingValue>, String> {
    if values.next_is("cleared") {
        values.exactly("cleared")?;
        return Ok(None);
    }
    read_value(values).map(Some)
}

fn read_holder(values: &mut Values<'_>) -> Result<NamedHolder, String> {
    if values.next_is("library") {
        values.exactly("library")?;
        return Ok(NamedHolder::Library);
    }
    values.exactly("notebook")?;
    quoted(values).map(NamedHolder::Notebook)
}

fn read_holder_before_colon(values: &mut Values<'_>) -> Result<NamedHolder, String> {
    if values.next_is("library:") {
        values.exactly("library:")?;
        return Ok(NamedHolder::Library);
    }
    let holder = read_holder(values)?;
    values.exactly(":")?;
    Ok(holder)
}

fn read_synced_entry(values: &mut Values<'_>) -> Result<SyncedEntry, String> {
    let setting = values.word("a setting's name")?.text.clone();
    let platform = if values.next_is("on") {
        values.exactly("on")?;
        values.word("a settings platform")?.text.clone()
    } else {
        String::new()
    };
    let value = read_value_or_cleared(values)?;
    values.exactly("at")?;
    Ok(SyncedEntry {
        setting,
        platform,
        value,
        changed: read_time_with_milliseconds(values)?,
    })
}

fn read_time_with_milliseconds(values: &mut Values<'_>) -> Result<Time, String> {
    let date = values.word("a date as yyyy-mm-dd")?;
    let time = values.word("a time as hh:mm:ss.mmm")?;
    if !time.text.contains('.') {
        return Err(format!(
            "expected a time with its milliseconds, as hh:mm:ss.mmm, but found \"{}\"",
            time.text
        ));
    }
    utc_time(&date.text, &time.text)
}

pub fn value_words(value: Option<&SettingValue>) -> String {
    match value {
        None => "cleared".to_owned(),
        Some(SettingValue::Number(number)) => number.to_string(),
        Some(SettingValue::Text(text)) => format!("\"{text}\""),
    }
}

pub fn holder_words(holder: &NamedHolder) -> String {
    match holder {
        NamedHolder::Library => "library".to_owned(),
        NamedHolder::Notebook(name) => format!("notebook \"{name}\""),
    }
}

/// Synced values as `expect synced settings` writes them after the holder, or `none`.
pub fn synced_words(entries: &[SyncedEntry]) -> String {
    if entries.is_empty() {
        return "none".to_owned();
    }
    entries
        .iter()
        .map(|entry| {
            let platform = if entry.platform.is_empty() {
                String::new()
            } else {
                format!(" on {}", entry.platform)
            };
            format!(
                "{}{platform} {} at {}",
                entry.setting,
                value_words(entry.value.as_ref()),
                utc_words(entry.changed)
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn appearance_asked(values: &mut Values) -> Result<AppearanceAsked, String> {
    values.one_of(
        "light, dark or platform's",
        &[
            ("light", AppearanceAsked::Always(Appearance::Light)),
            ("dark", AppearanceAsked::Always(Appearance::Dark)),
            ("platform's", AppearanceAsked::ThePlatforms),
        ],
    )
}

pub(super) fn light_or_dark(values: &mut Values) -> Result<Appearance, String> {
    values.one_of(
        "light or dark",
        &[("light", Appearance::Light), ("dark", Appearance::Dark)],
    )
}
