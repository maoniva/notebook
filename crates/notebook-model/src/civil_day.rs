const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS_FROM_THE_FIRST_OF_1970: [&str; 7] = [
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
];
const SHORT_NAME_BYTES: usize = 3;

pub struct CivilDay {
    pub year: i64,
    pub month: i64,
    pub day_of_month: i64,
    weekday: usize,
}

impl CivilDay {
    pub fn of(days_since_epoch: i32) -> Self {
        let shifted = i64::from(days_since_epoch) + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_from_march = (5 * day_of_year + 2) / 153;
        let day_of_month = day_of_year - (153 * month_from_march + 2) / 5 + 1;
        let month = if month_from_march < 10 {
            month_from_march + 3
        } else {
            month_from_march - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        Self {
            year,
            month,
            day_of_month,
            weekday: usize::try_from(days_since_epoch.rem_euclid(7)).unwrap_or(0),
        }
    }

    pub fn with_year_words(&self) -> String {
        format!(
            "{} {}, {}",
            self.short_month_name(),
            self.day_of_month,
            self.year
        )
    }

    pub fn short_month_name(&self) -> &'static str {
        &self.month_name()[..SHORT_NAME_BYTES]
    }

    pub fn month_name(&self) -> &'static str {
        MONTHS[usize::try_from(self.month - 1).unwrap_or(0)]
    }

    pub fn short_weekday_name(&self) -> &'static str {
        &self.weekday_name()[..SHORT_NAME_BYTES]
    }

    pub const fn weekday_name(&self) -> &'static str {
        WEEKDAYS_FROM_THE_FIRST_OF_1970[self.weekday]
    }
}
