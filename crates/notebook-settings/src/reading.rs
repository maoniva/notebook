use notebook_model::SettingValue;

use crate::date_pattern::date_pattern_reads;
use crate::declared::{Setting, SettingDefault, SettingRange};

pub(crate) fn default_value(setting: &Setting, body_text_size: u16) -> SettingValue {
    match setting.default {
        SettingDefault::Number(number) => SettingValue::Number(number),
        SettingDefault::Text(text) => SettingValue::Text(text.to_owned()),
        SettingDefault::BodyTextSize => SettingValue::Number(i64::from(body_text_size)),
    }
}

pub(crate) fn read_into_range(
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
            if date_pattern_reads(pattern) =>
        {
            Some(SettingValue::Text(pattern.clone()))
        }
        _ => None,
    };
    read.unwrap_or_else(|| default_value(setting, body_text_size))
}

fn nearest_offered(offered: &[i64], number: i64) -> Option<i64> {
    offered
        .iter()
        .copied()
        .min_by_key(|&candidate| (candidate.abs_diff(number), candidate))
}
