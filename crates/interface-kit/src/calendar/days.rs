use super::{CalendarDay, Weekday};

const DAYS_FROM_YEAR_0_MARCH_TO_1970: i64 = 719_468;
const DAYS_IN_400_YEARS: i64 = 146_097;

impl CalendarDay {
    /// The day `days` after 1 January 1970, by the Gregorian calendar.
    #[must_use]
    pub fn from_days_since_epoch(days: i32) -> Self {
        let shifted = i64::from(days) + DAYS_FROM_YEAR_0_MARCH_TO_1970;
        let era = shifted.div_euclid(DAYS_IN_400_YEARS);
        let day_of_era = shifted.rem_euclid(DAYS_IN_400_YEARS);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_from_march = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
        let month = if month_from_march < 10 {
            month_from_march + 3
        } else {
            month_from_march - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        Self {
            year: i32::try_from(year).unwrap_or(i32::MAX),
            month: u8::try_from(month).unwrap_or(1),
            day: u8::try_from(day).unwrap_or(1),
        }
    }

    /// How many days after 1 January 1970 it is, by the Gregorian calendar.
    #[must_use]
    pub fn days_since_epoch(self) -> i32 {
        let month = i64::from(self.month);
        let year = i64::from(self.year) - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let month_from_march = (month + 9) % 12;
        let day_of_year = (153 * month_from_march + 2) / 5 + i64::from(self.day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        let days = era * DAYS_IN_400_YEARS + day_of_era - DAYS_FROM_YEAR_0_MARCH_TO_1970;
        i32::try_from(days).unwrap_or(i32::MAX)
    }

    /// Which day of the week it is.
    #[must_use]
    pub fn weekday(self) -> Weekday {
        let thursday_based = (i64::from(self.days_since_epoch()) + 4).rem_euclid(7);
        Weekday::ALL[usize::try_from(thursday_based).unwrap_or(0)]
    }

    /// The day `days` after it, or before it when `days` is below 0.
    #[must_use]
    pub fn after_days(self, days: i32) -> Self {
        Self::from_days_since_epoch(self.days_since_epoch().saturating_add(days))
    }

    /// The same day `months` months after it, or before it when `months` is below 0, or that month's last day when
    /// it has no such day.
    #[must_use]
    pub fn after_months(self, months: i32) -> Self {
        let first = self.first_of_month_after(months);
        Self {
            day: self.day.min(days_in_month(first.year, first.month)),
            ..first
        }
    }

    /// The first day of the month `months` after its own.
    #[must_use]
    pub fn first_of_month_after(self, months: i32) -> Self {
        let counted = i64::from(self.year) * 12 + i64::from(self.month) - 1 + i64::from(months);
        Self {
            year: i32::try_from(counted.div_euclid(12)).unwrap_or(i32::MAX),
            month: u8::try_from(counted.rem_euclid(12) + 1).unwrap_or(1),
            day: 1,
        }
    }

    /// How many days its month has.
    #[must_use]
    pub const fn days_in_its_month(self) -> u8 {
        days_in_month(self.year, self.month)
    }
}

const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
