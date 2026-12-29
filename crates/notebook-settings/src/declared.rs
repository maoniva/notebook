use std::ops::RangeInclusive;

use crate::in_effect::{APPEARANCE_MODE_NAMES, FONT_NAMES, NOTE_DATE_SHOWN_NAMES};

/// How far a setting's value travels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reach {
    /// To every device, under no platform.
    EveryDevice,
    /// To the devices of each platform, with a value for each settings platform.
    EachPlatform,
    /// Nowhere beyond this device.
    ThisDevice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingRange {
    Named(&'static [&'static str]),
    Between { lowest: i64, highest: i64 },
    Offered(&'static [i64]),
    DatePattern,
    AnyText,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingDefault {
    Number(i64),
    Text(&'static str),
    BodyTextSize,
    ReplacesMisspelledWords,
    CapitalizesSentences,
}

/// One setting the app knows: a constant of this crate, with its name, reach, default and range, and whether a
/// notebook may hold a value of it.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Setting {
    name: &'static str,
    reach: Reach,
    pub(crate) default: SettingDefault,
    pub(crate) range: SettingRange,
    notebook_may_hold: bool,
}

impl Setting {
    /// A setting of text, such as a prompt, that goes to every device and only the library holds. Any text is in its
    /// range. No setting is declared with it yet: it is there for the settings of text of Phase 4.3, and until then
    /// only tests declare one (`docs/design/settings.md`, "What Phase 4.3 builds on").
    #[must_use]
    pub const fn library_text_for_every_device(name: &'static str, default: &'static str) -> Self {
        Self {
            name,
            reach: Reach::EveryDevice,
            default: SettingDefault::Text(default),
            range: SettingRange::AnyText,
            notebook_may_hold: false,
        }
    }

    /// The name storage and a record hold, fixed forever.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// How far its value travels when it is not kept on this device.
    #[must_use]
    pub const fn reach(&self) -> Reach {
        self.reach
    }

    /// Whether a notebook may hold a value of it in place of the library's.
    #[must_use]
    pub const fn notebook_may_hold(&self) -> bool {
        self.notebook_may_hold
    }

    /// The lowest and the highest value of a setting whose values are the whole numbers between them, such as the
    /// text size's 10 to 32; `None` for one that offers names, a few numbers, a date pattern or any text.
    #[must_use]
    pub const fn number_range(&self) -> Option<RangeInclusive<i64>> {
        match self.range {
            SettingRange::Between { lowest, highest } => Some(RangeInclusive::new(lowest, highest)),
            SettingRange::Named(_)
            | SettingRange::Offered(_)
            | SettingRange::DatePattern
            | SettingRange::AnyText => None,
        }
    }
}

const fn every_device(name: &'static str, default: SettingDefault, range: SettingRange) -> Setting {
    Setting {
        name,
        reach: Reach::EveryDevice,
        default,
        range,
        notebook_may_hold: true,
    }
}

const fn ten_thousandths(name: &'static str, default: i64, highest: i64) -> Setting {
    every_device(
        name,
        SettingDefault::Number(default),
        SettingRange::Between { lowest: 0, highest },
    )
}

/// Whether the app follows the system's look or is always light or dark.
pub const APPEARANCE_MODE: Setting = Setting {
    name: "appearance_mode",
    reach: Reach::ThisDevice,
    default: SettingDefault::Text(APPEARANCE_MODE_NAMES[0]),
    range: SettingRange::Named(&APPEARANCE_MODE_NAMES),
    notebook_may_hold: false,
};
/// The font of the text.
pub const FONT: Setting = every_device(
    "font",
    SettingDefault::Text(FONT_NAMES[0]),
    SettingRange::Named(&FONT_NAMES),
);
/// The weight of body text.
pub const FONT_WEIGHT: Setting = Setting {
    name: "font_weight",
    reach: Reach::EachPlatform,
    default: SettingDefault::Number(400),
    range: SettingRange::Offered(&[300, 350, 400]),
    notebook_may_hold: true,
};
/// The text size, in whole pixels.
pub const TEXT_SIZE: Setting = Setting {
    name: "text_size",
    reach: Reach::ThisDevice,
    default: SettingDefault::BodyTextSize,
    range: SettingRange::Between {
        lowest: 10,
        highest: 32,
    },
    notebook_may_hold: true,
};
/// The line height, in ten-thousandths of the text size.
pub const LINE_HEIGHT: Setting = every_device(
    "line_height",
    SettingDefault::Number(15294),
    SettingRange::Between {
        lowest: 10000,
        highest: 25000,
    },
);
/// The text width, in whole pixels.
pub const TEXT_WIDTH: Setting = every_device(
    "text_width",
    SettingDefault::Number(544),
    SettingRange::Between {
        lowest: 400,
        highest: 1200,
    },
);
/// The side margin, in whole pixels.
pub const SIDE_MARGIN: Setting = Setting {
    name: "side_margin",
    reach: Reach::ThisDevice,
    default: SettingDefault::Number(24),
    range: SettingRange::Between {
        lowest: 4,
        highest: 48,
    },
    notebook_may_hold: true,
};
/// The space below a body block, in ten-thousandths of a line.
pub const BLOCK_SPACING: Setting = ten_thousandths("block_spacing", 3077, 10000);
/// The indent of a body block's first line, in ten-thousandths of the width of the digit 0.
pub const FIRST_LINE_INDENT: Setting = ten_thousandths("first_line_indent", 0, 100_000);
/// The space between list items, in ten-thousandths of a line.
pub const LIST_ITEM_SPACING: Setting = ten_thousandths("list_item_spacing", 3077, 10000);
/// The note spacing, in ten-thousandths of the room a margin can take.
pub const NOTE_SPACING: Setting = ten_thousandths("note_spacing", 10000, 10000);
/// The note separator's opacity, in ten-thousandths.
pub const NOTE_SEPARATOR_OPACITY: Setting = ten_thousandths("note_separator_opacity", 10000, 10000);
/// The note separator's width, in ten-thousandths of the way from 40 pixels to the text column's width.
pub const NOTE_SEPARATOR_WIDTH: Setting = ten_thousandths("note_separator_width", 10000, 10000);
/// Which of a note's dates the note date shows, if any.
pub const NOTE_DATE_SHOWN: Setting = every_device(
    "note_date_shown",
    SettingDefault::Text(NOTE_DATE_SHOWN_NAMES[0]),
    SettingRange::Named(&NOTE_DATE_SHOWN_NAMES),
);
/// The patterns the app offers for the note date, the first its default.
pub const OFFERED_NOTE_DATE_PATTERNS: [&str; 7] = [
    "MMMM d, yyyy",
    "EEEE, MMMM d, yyyy",
    "EEE, MMM d, yyyy",
    "MMM d, yyyy",
    "d MMMM yyyy",
    "M/d/yy",
    "yyyy-MM-dd",
];
/// The note date's pattern of Unicode's date codes.
pub const NOTE_DATE_FORMAT: Setting = every_device(
    "note_date_format",
    SettingDefault::Text(OFFERED_NOTE_DATE_PATTERNS[0]),
    SettingRange::DatePattern,
);
/// The note date's opacity, in ten-thousandths.
pub const NOTE_DATE_OPACITY: Setting = ten_thousandths("note_date_opacity", 6000, 10000);
/// The note date's size, in ten-thousandths of the way from body text to a large heading.
pub const NOTE_DATE_SIZE: Setting = ten_thousandths("note_date_size", 0, 10000);
/// The space below the note date, in whole lines.
pub const NOTE_DATE_SPACE_BELOW: Setting = every_device(
    "note_date_space_below",
    SettingDefault::Number(1),
    SettingRange::Between {
        lowest: 0,
        highest: 3,
    },
);

const fn typing_switch(name: &'static str, default: SettingDefault) -> Setting {
    Setting {
        name,
        reach: Reach::ThisDevice,
        default,
        range: SettingRange::Between {
            lowest: 0,
            highest: 1,
        },
        notebook_may_hold: false,
    }
}

/// Whether misspelled words are found and underlined, 1 or 0.
pub const CHECK_SPELLING: Setting = typing_switch("check_spelling", SettingDefault::Number(1));
/// Whether a misspelled word just typed is corrected, 1 or 0: the platform's own switch until a person chooses.
pub const CORRECT_SPELLING: Setting =
    typing_switch("correct_spelling", SettingDefault::ReplacesMisspelledWords);
/// Whether the start of a sentence gets a capital as it is typed, 1 or 0: the platform's own switch until a person
/// chooses.
pub const CAPITALIZE_SENTENCES: Setting =
    typing_switch("capitalize_sentences", SettingDefault::CapitalizesSentences);

/// Every setting of the Appearance panel, in the pane's order.
pub const APPEARANCE_SETTINGS: [&Setting; 18] = [
    &APPEARANCE_MODE,
    &FONT,
    &FONT_WEIGHT,
    &TEXT_SIZE,
    &LINE_HEIGHT,
    &TEXT_WIDTH,
    &SIDE_MARGIN,
    &BLOCK_SPACING,
    &FIRST_LINE_INDENT,
    &LIST_ITEM_SPACING,
    &NOTE_SPACING,
    &NOTE_SEPARATOR_OPACITY,
    &NOTE_SEPARATOR_WIDTH,
    &NOTE_DATE_SHOWN,
    &NOTE_DATE_FORMAT,
    &NOTE_DATE_OPACITY,
    &NOTE_DATE_SIZE,
    &NOTE_DATE_SPACE_BELOW,
];

const TYPING_SETTINGS: [&Setting; 3] = [&CHECK_SPELLING, &CORRECT_SPELLING, &CAPITALIZE_SENTENCES];

/// The setting that a stored name names, of the Appearance panel, of spelling or of capitals, if this build knows it.
#[must_use]
pub fn setting_named(name: &str) -> Option<&'static Setting> {
    appearance_setting_named(name).or_else(|| {
        TYPING_SETTINGS
            .into_iter()
            .find(|setting| setting.name == name)
    })
}

/// The setting of the Appearance panel that a stored name names, if this build knows it.
#[must_use]
pub fn appearance_setting_named(name: &str) -> Option<&'static Setting> {
    APPEARANCE_SETTINGS
        .into_iter()
        .find(|setting| setting.name == name)
}
