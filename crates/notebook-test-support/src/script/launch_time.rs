use notebook_model::Time;

const SECONDS_PER_DAY: i64 = 86_400;

/// The time that `date` (`yyyy-mm-dd`) and `time` (`hh:mm:ss`, or `hh:mm:ss.mmm` with milliseconds) name in UTC.
pub fn utc_time(date: &str, time: &str) -> Result<Time, String> {
    let (time, millis) = time.split_once('.').unwrap_or((time, "000"));
    let millis: i64 = Some(millis)
        .filter(|millis| millis.len() == 3)
        .and_then(|millis| millis.parse().ok())
        .ok_or_else(|| format!("expected milliseconds as three digits, but found \"{millis}\""))?;
    let date_parts = parts(date, '-', [(1, 9_999), (1, 12), (1, 31)])
        .ok_or_else(|| format!("expected a date as yyyy-mm-dd, but found \"{date}\""))?;
    let time_parts = parts(time, ':', [(0, 23), (0, 59), (0, 59)])
        .ok_or_else(|| format!("expected a time as hh:mm:ss, but found \"{time}\""))?;
    let [year, month, day] = date_parts;
    let [hours, minutes, seconds] = time_parts;
    let seconds_since_1970 = days_since_1970(year, month, day) * SECONDS_PER_DAY
        + hours * 3_600
        + minutes * 60
        + seconds;
    Ok(Time::from_unix_millis(seconds_since_1970 * 1_000 + millis))
}

/// How many days after 1 January 1970 `date` (`yyyy-mm-dd`) is.
pub fn days_since_epoch(date: &str) -> Result<i32, String> {
    let midnight = utc_time(date, "00:00:00")?.unix_millis();
    i32::try_from(midnight.div_euclid(SECONDS_PER_DAY * 1_000))
        .map_err(|error| format!("the day {date} is out of range: {error}"))
}

fn parts(text: &str, separator: char, ranges: [(i64, i64); 3]) -> Option<[i64; 3]> {
    let mut values = [0; 3];
    let mut pieces = text.split(separator);
    for (value, (low, high)) in values.iter_mut().zip(ranges) {
        let piece = pieces.next()?;
        *value = piece
            .parse()
            .ok()
            .filter(|parsed| (low..=high).contains(parsed))?;
    }
    pieces.next().is_none().then_some(values)
}

const fn days_since_1970(year: i64, month: i64, day: i64) -> i64 {
    let year_from_march = if month <= 2 { year - 1 } else { year };
    let era = year_from_march.div_euclid(400);
    let year_of_era = year_from_march - era * 400;
    let month_from_march = (month + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// `time` in UTC, written as `yyyy-mm-dd hh:mm:ss.mmm`.
pub fn utc_words(time: Time) -> String {
    let millis = time.unix_millis();
    let days = millis.div_euclid(SECONDS_PER_DAY * 1_000);
    let millis_of_day = millis.rem_euclid(SECONDS_PER_DAY * 1_000);
    format!(
        "{} {:02}:{:02}:{:02}.{:03}",
        date_words(days),
        millis_of_day / 3_600_000,
        millis_of_day / 60_000 % 60,
        millis_of_day / 1_000 % 60,
        millis_of_day % 1_000
    )
}

/// The day `days` after 1 January 1970, written as `yyyy-mm-dd`.
pub fn date_words(days: i64) -> String {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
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
    format!("{year:04}-{month:02}-{day:02}")
}
