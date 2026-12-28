use super::frame_timing::refreshes_missed;
use super::trace_entries::{MenuMoment, ScrollTrace, ScrollTraceEntry};

/// How one opening of a menu went, from the input that asked for it until the next menu was asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MenuOpening {
    /// The time from the input that asked for the menu to its first sight, or `None` when it never showed.
    pub shown_after_ms: Option<f64>,
    /// The refreshes of the display the main thread missed from that input to the one that dismissed the menu.
    pub refreshes_missed_opening: usize,
    /// The time from the input that dismissed the menu until none of it showed, or `None` when it never went.
    pub gone_after_ms: Option<f64>,
    /// The refreshes the main thread missed from the dismissal until the next menu was asked for.
    pub refreshes_missed_closing: usize,
}

/// The openings of a menu in one trace, in order, beside the refreshes before the first of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuOpenings {
    /// Each opening.
    pub openings: Vec<MenuOpening>,
    /// The refreshes the main thread was told of before the first menu was asked for.
    pub refreshes_at_rest: usize,
    /// The refreshes it missed before then, which are not the menu's doing.
    pub refreshes_missed_at_rest: usize,
}

impl MenuOpenings {
    /// The openings `trace` recorded.
    #[must_use]
    pub fn of(trace: &ScrollTrace) -> Self {
        let mut entries = trace.entries.clone();
        entries.sort_by(|a, b| a.at_ms().total_cmp(&b.at_ms()));
        let mut found = Self::default();
        let (mut asked_ms, mut dismissed_ms, mut refreshed_ms) = (0.0, None, None);
        for entry in entries {
            match entry {
                ScrollTraceEntry::Refresh { at_ms, interval_ms } => {
                    let missed = refreshed_ms
                        .replace(at_ms)
                        .map_or(0, |last: f64| refreshes_missed(at_ms - last, interval_ms));
                    match (found.openings.last_mut(), dismissed_ms) {
                        (None, _) => {
                            found.refreshes_at_rest += 1;
                            found.refreshes_missed_at_rest += missed;
                        }
                        (Some(opening), None) => opening.refreshes_missed_opening += missed,
                        (Some(opening), Some(_)) => opening.refreshes_missed_closing += missed,
                    }
                }
                ScrollTraceEntry::Menu {
                    at_ms,
                    moment: MenuMoment::Asked,
                } => {
                    found.openings.push(MenuOpening::default());
                    (asked_ms, dismissed_ms) = (at_ms, None);
                }
                ScrollTraceEntry::Menu { at_ms, moment } => {
                    let Some(opening) = found.openings.last_mut() else {
                        continue;
                    };
                    match moment {
                        MenuMoment::Shown => {
                            opening.shown_after_ms.get_or_insert(at_ms - asked_ms);
                        }
                        MenuMoment::Dismissed => dismissed_ms = Some(at_ms),
                        MenuMoment::Gone if opening.shown_after_ms.is_some() => {
                            opening.gone_after_ms = opening
                                .gone_after_ms
                                .or_else(|| dismissed_ms.map(|dismissed| at_ms - dismissed));
                        }
                        MenuMoment::Gone | MenuMoment::Asked => {}
                    }
                }
                _ => {}
            }
        }
        found
    }
}

/// How the openings of a menu went over several traces, the first of each apart, since a program's first menu also
/// waits for what the later ones find ready.
///
/// Written out, it gives the median and the range of the times, and how many refreshes were missed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuOpeningsReport {
    first: Vec<MenuOpening>,
    later: Vec<MenuOpening>,
    refreshes_at_rest: usize,
    refreshes_missed_at_rest: usize,
}

impl MenuOpeningsReport {
    /// The report of what each of several traces recorded.
    #[must_use]
    pub fn of(traces: &[MenuOpenings]) -> Self {
        let mut report = Self::default();
        for trace in traces {
            report.first.extend(trace.openings.iter().take(1));
            report.later.extend(trace.openings.iter().skip(1));
            report.refreshes_at_rest += trace.refreshes_at_rest;
            report.refreshes_missed_at_rest += trace.refreshes_missed_at_rest;
        }
        report
    }
}

impl std::fmt::Display for MenuOpeningsReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (which, openings) in [("first", &self.first), ("later", &self.later)] {
            writeln!(f, "{which} openings: {}", openings.len())?;
            if openings.is_empty() {
                continue;
            }
            write_times(f, "shown after", openings, |opening| opening.shown_after_ms)?;
            write_missed(f, "opening", openings, |opening| {
                opening.refreshes_missed_opening
            })?;
            write_times(f, "gone after", openings, |opening| opening.gone_after_ms)?;
            write_missed(f, "closing", openings, |opening| {
                opening.refreshes_missed_closing
            })?;
        }
        writeln!(
            f,
            "at rest before them: {} of {} refreshes missed",
            self.refreshes_missed_at_rest,
            self.refreshes_at_rest + self.refreshes_missed_at_rest
        )
    }
}

fn write_times(
    f: &mut std::fmt::Formatter<'_>,
    what: &str,
    openings: &[MenuOpening],
    time_of: impl Fn(&MenuOpening) -> Option<f64>,
) -> std::fmt::Result {
    let mut times: Vec<f64> = openings.iter().filter_map(time_of).collect();
    times.sort_by(f64::total_cmp);
    let middle = times.len() / 2;
    let written = match (times.first(), times.last()) {
        (Some(shortest), Some(longest)) => {
            let median = f64::midpoint(times[(times.len() - 1) / 2], times[middle]);
            format!("median {median:.1} ms, from {shortest:.1} to {longest:.1}")
        }
        _ => "no time".to_owned(),
    };
    match openings.len() - times.len() {
        0 => writeln!(f, "  {what}: {written}"),
        never => writeln!(f, "  {what}: {written}, and {never} never"),
    }
}

fn write_missed(
    f: &mut std::fmt::Formatter<'_>,
    during: &str,
    openings: &[MenuOpening],
    missed_in: impl Fn(&MenuOpening) -> usize,
) -> std::fmt::Result {
    let missed: Vec<usize> = openings.iter().map(missed_in).collect();
    writeln!(
        f,
        "  refreshes missed {during}: {}, at most {} in one",
        missed.iter().sum::<usize>(),
        missed.iter().max().copied().unwrap_or(0)
    )
}
