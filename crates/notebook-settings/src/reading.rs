use notebook_model::{DatePattern, SettingValue};

use crate::declared::{Setting, SettingDefault, SettingRange};

fn default_value(setting: &Setting, body_text_size: u16) -> SettingValue {
    match setting.default {
        SettingDefault::Number(number) => SettingValue::Number(number),
        SettingDefault::Text(text) => SettingValue::Text(text.to_owned()),
        SettingDefault::BodyTextSize => SettingValue::Number(i64::from(body_text_size)),
    }
}

pub fn read_into_range(
    setting: &Setting,
    stored: Option<&SettingValue>,
    body_text_size: u16,
) -> SettingValue {
    let read = match (setting.range, stored) {
        (SettingRange::Named(names), Some(SettingValue::Text(text)))
            if names.contains(&text.as_str()) =>
        {
            Some(SettingValue::Text(text.clone()))
        }
        (SettingRange::Between { lowest, highest }, Some(SettingValue::Number(number))) => {
            Some(SettingValue::Number((*number).clamp(lowest, highest)))
        }
        (SettingRange::Offered(offered), Some(SettingValue::Number(number))) => {
            nearest_offered(offered, *number).map(SettingValue::Number)
        }
        (SettingRange::DatePattern, Some(SettingValue::Text(pattern)))
            if DatePattern::read(pattern).is_ok() =>
        {
            Some(SettingValue::Text(pattern.clone()))
        }
        (SettingRange::AnyText, Some(SettingValue::Text(text))) => {
            Some(SettingValue::Text(text.clone()))
        }
        _ => None,
    };
    read.unwrap_or_else(|| default_value(setting, body_text_size))
}

pub fn date_pattern_in_range(pattern: &str) -> DatePattern {
    DatePattern::read(pattern).expect("a date pattern is read into range as one that reads")
}

fn nearest_offered(offered: &[i64], number: i64) -> Option<i64> {
    offered
        .iter()
        .copied()
        .min_by_key(|&candidate| (candidate.abs_diff(number), candidate))
}
