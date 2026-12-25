use std::ops::RangeInclusive;

use host_contract::TimeZoneOffsetChange;

use super::ZoneFileProblem;

const SECONDS_IN_A_DAY: i64 = 86_400;
const SECONDS_IN_AN_HOUR: i32 = 3_600;
const CHANGE_TIME_UNSAID: i32 = 2 * SECONDS_IN_AN_HOUR;
const LONGEST_RULE_HOURS: i32 = 167;
const DAYS_IN_A_COMMON_YEAR: u16 = 365;
const FIRST_DAY_AFTER_THE_LEAP_DAY: u16 = 60;
const YEARS_WHOSE_CHANGES_CAN_HOLD_AT_1970: RangeInclusive<i64> = 1968..=1970;
const WEEKDAY_OF_NEW_YEAR_1970: i64 = 4;

#[derive(Clone, Copy, Debug)]
pub(super) struct FooterRule {
    standard_offset_seconds: i32,
    summer: Option<SummerTime>,
}

#[derive(Clone, Copy, Debug)]
struct SummerTime {
    offset_seconds: i32,
    starts: RuleDay,
    starts_at_local_seconds: i32,
    ends: RuleDay,
    ends_at_local_seconds: i32,
}

#[derive(Clone, Copy, Debug)]
enum RuleDay {
    MonthWeekDay { month: u8, week: u8, weekday: u8 },
    DayLeavingOutLeapDay(u16),
    DayFromZero(u16),
}

impl FooterRule {
    pub(super) fn read(text: &[u8]) -> Result<Self, ZoneFileProblem> {
        let mut reader = RuleReader { text, place: 0 };
        let rule = reader
            .rule()
            .ok_or(ZoneFileProblem::FooterRuleDoesNotRead)?;
        if reader.place == text.len() {
            Ok(rule)
        } else {
            Err(ZoneFileProblem::FooterRuleDoesNotRead)
        }
    }

    pub(super) fn changes_since_1970_between(
        self,
        after: i64,
        before: i64,
    ) -> Vec<TimeZoneOffsetChange> {
        let after = after.max(0);
        let Some(summer) = self.summer else {
            return Vec::new();
        };
        if after >= before {
            return Vec::new();
        }
        let first_year = year_of_day_since_1970(after.div_euclid(SECONDS_IN_A_DAY)) - 1;
        let last_year = year_of_day_since_1970((before - 1).div_euclid(SECONDS_IN_A_DAY)) + 1;
        let mut changes = self.sorted_changes_in_years(summer, first_year..=last_year);
        changes.retain(|change| change.at_unix_seconds > after && change.at_unix_seconds < before);
        changes
    }

    pub(super) fn offset_seconds_at_1970(self) -> i32 {
        let Some(summer) = self.summer else {
            return self.standard_offset_seconds;
        };
        self.sorted_changes_in_years(summer, YEARS_WHOSE_CHANGES_CAN_HOLD_AT_1970)
            .iter()
            .rev()
            .find(|change| change.at_unix_seconds <= 0)
            .map_or(self.standard_offset_seconds, |change| change.offset_seconds)
    }

    fn sorted_changes_in_years(
        self,
        summer: SummerTime,
        years: RangeInclusive<i64>,
    ) -> Vec<TimeZoneOffsetChange> {
        let mut changes: Vec<TimeZoneOffsetChange> = years
            .flat_map(|year| self.changes_in(summer, year))
            .collect();
        changes.sort_by_key(|change| change.at_unix_seconds);
        changes
    }

    fn changes_in(self, summer: SummerTime, year: i64) -> [TimeZoneOffsetChange; 2] {
        let start = summer.starts.day_in(year) * SECONDS_IN_A_DAY
            + i64::from(summer.starts_at_local_seconds)
            - i64::from(self.standard_offset_seconds);
        let end = summer.ends.day_in(year) * SECONDS_IN_A_DAY
            + i64::from(summer.ends_at_local_seconds)
            - i64::from(summer.offset_seconds);
        [
            TimeZoneOffsetChange {
                at_unix_seconds: start,
                offset_seconds: summer.offset_seconds,
            },
            TimeZoneOffsetChange {
                at_unix_seconds: end,
                offset_seconds: self.standard_offset_seconds,
            },
        ]
    }
}

impl RuleDay {
    fn day_in(self, year: i64) -> i64 {
        let leap = is_leap_year(year);
        match self {
            Self::MonthWeekDay {
                month,
                week,
                weekday,
            } => {
                let first = day_from_civil(year, month, 1);
                let first_weekday = (first + WEEKDAY_OF_NEW_YEAR_1970).rem_euclid(7);
                let mut day = first
                    + (i64::from(weekday) - first_weekday).rem_euclid(7)
                    + 7 * (i64::from(week) - 1);
                while day >= first + i64::from(month_len(month, leap)) {
                    day -= 7;
                }
                day
            }
            Self::DayLeavingOutLeapDay(day) => {
                let past_leap_day = leap && day >= FIRST_DAY_AFTER_THE_LEAP_DAY;
                day_from_civil(year, 1, 1) + i64::from(day) - 1 + i64::from(past_leap_day)
            }
            Self::DayFromZero(day) => day_from_civil(year, 1, 1) + i64::from(day),
        }
    }
}

struct RuleReader<'text> {
    text: &'text [u8],
    place: usize,
}

impl RuleReader<'_> {
    fn rule(&mut self) -> Option<FooterRule> {
        self.name()?;
        let standard_offset_seconds = self.offset_east_of_utc()?;
        if self.peek().is_none() {
            return Some(FooterRule {
                standard_offset_seconds,
                summer: None,
            });
        }
        self.name()?;
        let offset_seconds = match self.peek() {
            Some(b',') => standard_offset_seconds + SECONDS_IN_AN_HOUR,
            _ => self.offset_east_of_utc()?,
        };
        self.expect(b',')?;
        let (starts, starts_at_local_seconds) = self.day_and_time()?;
        self.expect(b',')?;
        let (ends, ends_at_local_seconds) = self.day_and_time()?;
        Some(FooterRule {
            standard_offset_seconds,
            summer: Some(SummerTime {
                offset_seconds,
                starts,
                starts_at_local_seconds,
                ends,
                ends_at_local_seconds,
            }),
        })
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.place).copied()
    }

    fn expect(&mut self, byte: u8) -> Option<()> {
        (self.peek()? == byte).then(|| self.place += 1)
    }

    fn take_while(&mut self, keep: impl Fn(u8) -> bool) -> &[u8] {
        let start = self.place;
        while self.peek().is_some_and(&keep) {
            self.place += 1;
        }
        self.text.get(start..self.place).unwrap_or_default()
    }

    fn name(&mut self) -> Option<()> {
        if self.peek() == Some(b'<') {
            self.take_while(|byte| byte != b'>');
            return self.expect(b'>');
        }
        (self.take_while(|byte| byte.is_ascii_alphabetic()).len() >= 3).then_some(())
    }

    fn number(&mut self) -> Option<i32> {
        let digits = self.take_while(|byte| byte.is_ascii_digit());
        std::str::from_utf8(digits).ok()?.parse().ok()
    }

    fn offset_east_of_utc(&mut self) -> Option<i32> {
        self.time().map(|seconds_west_of_utc| -seconds_west_of_utc)
    }

    fn day_number(&mut self, days: RangeInclusive<u16>) -> Option<u16> {
        u16::try_from(self.number()?)
            .ok()
            .filter(|day| days.contains(day))
    }

    fn time(&mut self) -> Option<i32> {
        let sign = match self.peek() {
            Some(b'-') => -1,
            _ => 1,
        };
        if matches!(self.peek(), Some(b'-' | b'+')) {
            self.place += 1;
        }
        let hours = self.number().filter(|hours| *hours <= LONGEST_RULE_HOURS)?;
        let mut seconds = hours * SECONDS_IN_AN_HOUR;
        for unit in [60, 1] {
            if self.expect(b':').is_none() {
                break;
            }
            seconds += self.number().filter(|part| *part < 60)? * unit;
        }
        Some(sign * seconds)
    }

    fn day_and_time(&mut self) -> Option<(RuleDay, i32)> {
        let day = match self.peek()? {
            b'M' => {
                self.place += 1;
                let month = u8::try_from(self.number()?).ok()?;
                self.expect(b'.')?;
                let week = u8::try_from(self.number()?).ok()?;
                self.expect(b'.')?;
                let weekday = u8::try_from(self.number()?).ok()?;
                let reads = (1..=12).contains(&month) && (1..=5).contains(&week) && weekday <= 6;
                reads.then_some(RuleDay::MonthWeekDay {
                    month,
                    week,
                    weekday,
                })?
            }
            b'J' => {
                self.place += 1;
                RuleDay::DayLeavingOutLeapDay(self.day_number(1..=DAYS_IN_A_COMMON_YEAR)?)
            }
            _ => RuleDay::DayFromZero(self.day_number(0..=DAYS_IN_A_COMMON_YEAR)?),
        };
        let time = if self.expect(b'/').is_some() {
            self.time()?
        } else {
            CHANGE_TIME_UNSAID
        };
        Some((day, time))
    }
}

const fn is_leap_year(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

const fn month_len(month: u8, leap: bool) -> u8 {
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn day_from_civil(year: i64, month: u8, day: u8) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_from_march = (i64::from(month) + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn year_of_day_since_1970(day: i64) -> i64 {
    let mut year = 1970 + day / 366;
    while day_from_civil(year + 1, 1, 1) <= day {
        year += 1;
    }
    year
}
