use notebook_model::Time;

const SECONDS_PER_DAY: i64 = 86_400;

/// The time that `date` (`yyyy-mm-dd`) and `time` (`hh:mm:ss`) name in UTC.
pub fn utc_time(date: &str, time: &str) -> Result<Time, String> {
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
    Ok(Time::from_unix_millis(seconds_since_1970 * 1_000))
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
