use notebook_model::{SettingValue, Time};
use notebook_settings::Setting;

use super::{SceneLibrary, SceneLines, read_launch_time};
use crate::script::Failure;
use crate::script::setting_steps::{NamedHolder, read_setting, read_value_or_cleared};
use crate::script::words::{Values, Word};

/// A `setting` line of a scene, which stores a value or the flag in a device's library file before launch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingLine {
    pub line: usize,
    /// The device whose library file it writes, in a scene of several devices.
    pub device: Option<String>,
    pub setting: &'static Setting,
    pub stored: StoredBySettingLine,
}

/// What a `setting` line stores.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoredBySettingLine {
    /// A holder's value, or none for one cleared, at the time the line gives.
    Value {
        holder: NamedHolder,
        value: Option<SettingValue>,
        changed: Option<Time>,
    },
    /// The flag that keeps the setting on this device.
    KeptOnThisDevice,
}

/// Whether `words` are a `setting` line that names its device.
pub fn is_setting_line_on_a_device(words: &[Word]) -> bool {
    match words {
        [on, _, setting, ..] => {
            !on.quoted && on.text == "on" && !setting.quoted && setting.text == "setting"
        }
        _ => false,
    }
}

/// The device a line or step names after `on`, as in `on A: refresh`.
pub fn read_device_before_colon(values: &mut Values<'_>) -> Result<String, String> {
    let named = values.word("a device's name and a colon, such as A:")?;
    named
        .text
        .strip_suffix(':')
        .filter(|name| !name.is_empty() && !named.quoted)
        .map(str::to_owned)
        .ok_or_else(|| {
            format!(
                "expected a device's name and a colon, but found \"{}\"",
                named.text
            )
        })
}

impl SceneLines {
    pub(super) fn read_setting_on_a_device(
        &mut self,
        line: usize,
        words: &[Word],
    ) -> Result<(), String> {
        let mut values = Values::new(words);
        values.exactly("on")?;
        let device = read_device_before_colon(&mut values)?;
        values.exactly("setting")?;
        self.read_setting(line, Some(device), &mut values)?;
        values.end()
    }

    pub(super) fn read_setting(
        &mut self,
        line: usize,
        device: Option<String>,
        values: &mut Values<'_>,
    ) -> Result<(), String> {
        self.settings.push(SettingLine {
            line,
            device,
            setting: read_setting(values)?,
            stored: read_stored(values)?,
        });
        Ok(())
    }
}

fn read_stored(values: &mut Values<'_>) -> Result<StoredBySettingLine, String> {
    if values.next_is("kept") {
        for word in ["kept", "on", "this", "device"] {
            values.exactly(word)?;
        }
        return Ok(StoredBySettingLine::KeptOnThisDevice);
    }
    let holder = if values.next_is("of") {
        values.exactly("of")?;
        values.exactly("notebook")?;
        NamedHolder::Notebook(crate::script::block_lines::quoted(values)?)
    } else {
        NamedHolder::Library
    };
    let value = read_value_or_cleared(values)?;
    let changed = if values.next_is("changed") {
        values.exactly("changed")?;
        values.exactly("at")?;
        Some(read_launch_time(values)?)
    } else {
        None
    };
    Ok(StoredBySettingLine::Value {
        holder,
        value,
        changed,
    })
}

/// Refuses a `setting` line of a scene with no library file to store it in, or one that names a device the scene
/// does not, or names none among several.
pub fn check_setting_lines(
    settings: &[SettingLine],
    devices: &[String],
    library: &SceneLibrary,
) -> Result<(), Failure> {
    for setting in settings {
        let refused = |message: String| {
            Err(Failure {
                line: setting.line,
                message,
            })
        };
        if matches!(library, SceneLibrary::Controls(_)) {
            return refused("a page of controls has no library to hold a setting".to_owned());
        }
        match &setting.device {
            None if !devices.is_empty() => {
                return refused(
                    "in a scene of several devices a setting line names its device, as in \"on A: setting ...\""
                        .to_owned(),
                );
            }
            Some(device) if !devices.contains(device) => {
                return refused(format!("the scene names no device {device}"));
            }
            _ => {}
        }
    }
    Ok(())
}
