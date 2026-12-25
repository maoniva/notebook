use notebook_model::{DatePattern, DatePatternProblem};

const DECEMBER_19_2026: i32 = 20_806;
const JANUARY_5_2008: i32 = 13_883;

fn words(pattern: &str, day: i32) -> String {
    DatePattern::read(pattern)
        .unwrap_or_else(|problem| panic!("{pattern} does not read: {problem:?}"))
        .words(day)
}

#[test]
fn each_format_offered_writes_a_day_of_two_figures_and_one_of_one() {
    for (pattern, of_two_figures, of_one_figure) in [
        ("MMMM d, yyyy", "December 19, 2026", "January 5, 2008"),
        (
            "EEEE, MMMM d, yyyy",
            "Saturday, December 19, 2026",
            "Saturday, January 5, 2008",
        ),
        ("EEE, MMM d, yyyy", "Sat, Dec 19, 2026", "Sat, Jan 5, 2008"),
        ("MMM d, yyyy", "Dec 19, 2026", "Jan 5, 2008"),
        ("d MMMM yyyy", "19 December 2026", "5 January 2008"),
        ("M/d/yy", "12/19/26", "1/5/08"),
        ("yyyy-MM-dd", "2026-12-19", "2008-01-05"),
    ] {
        assert_eq!(words(pattern, DECEMBER_19_2026), of_two_figures);
        assert_eq!(words(pattern, JANUARY_5_2008), of_one_figure);
    }
}

#[test]
fn each_code_writes_a_day_of_two_figures_and_one_of_one() {
    for (code, of_two_figures, of_one_figure) in [
        ("EEEE", "Saturday", "Saturday"),
        ("EEE", "Sat", "Sat"),
        ("d", "19", "5"),
        ("dd", "19", "05"),
        ("MMMM", "December", "January"),
        ("MMM", "Dec", "Jan"),
        ("MM", "12", "01"),
        ("M", "12", "1"),
        ("yy", "26", "08"),
        ("yyyy", "2026", "2008"),
    ] {
        assert_eq!(words(code, DECEMBER_19_2026), of_two_figures);
        assert_eq!(words(code, JANUARY_5_2008), of_one_figure);
    }
}

#[test]
fn the_days_of_a_week_are_named_across_the_start_of_1970() {
    assert_eq!(
        [-3, -2, -1, 0, 1, 2, 3].map(|day| words("EEEE d", day)),
        [
            "Monday 29",
            "Tuesday 30",
            "Wednesday 31",
            "Thursday 1",
            "Friday 2",
            "Saturday 3",
            "Sunday 4",
        ]
    );
}

#[test]
fn words_in_single_quotes_and_every_character_but_a_letter_stand_for_themselves() {
    for (pattern, written) in [
        ("'on' MMMM d", "on December 19"),
        ("'d MMMM'", "d MMMM"),
        ("d 'o''clock'", "19 o'clock"),
        ("MMM ''yy", "Dec '26"),
        ("''''", "''"),
        ("'''yy'''", "'yy'"),
        ("d. (M) – 7 · 🎄", "19. (12) – 7 · 🎄"),
        ("ddMMyyyy", "19122026"),
        ("'le 'd' décembre'", "le 19 décembre"),
    ] {
        assert_eq!(words(pattern, DECEMBER_19_2026), written);
    }
}

#[test]
fn a_pattern_that_does_not_read_says_why() {
    let no_code = |letters: &str| DatePatternProblem::NoSuchCode(letters.to_owned());
    for (pattern, problem) in [
        ("", DatePatternProblem::Empty),
        ("  ", DatePatternProblem::Empty),
        ("'  '", DatePatternProblem::Empty),
        ("MMMMM d", no_code("MMMMM")),
        ("EE", no_code("EE")),
        ("d MMMM y", no_code("y")),
        ("yyy", no_code("yyy")),
        ("ddd", no_code("ddd")),
        ("d of MMMM", no_code("o")),
        ("d é", no_code("é")),
        ("d 'of MMMM", DatePatternProblem::QuoteLeftOpen),
        ("d '", DatePatternProblem::QuoteLeftOpen),
        ("'''", DatePatternProblem::QuoteLeftOpen),
    ] {
        assert_eq!(DatePattern::read(pattern), Err(problem), "{pattern}");
    }
}

#[test]
fn a_pattern_reads_up_to_64_bytes() {
    assert_eq!(words(&"-".repeat(64), DECEMBER_19_2026), "-".repeat(64));
    assert_eq!(
        DatePattern::read(&"-".repeat(65)),
        Err(DatePatternProblem::TooLong)
    );
    assert_eq!(
        DatePattern::read(&"é".repeat(33)),
        Err(DatePatternProblem::TooLong)
    );
}

#[test]
fn a_pattern_with_a_line_break_does_not_read_in_quotes_or_outside() {
    for pattern in [
        "\nd",
        "d\n",
        "d\nMMMM",
        "d\rMMMM",
        "d\u{b}MMMM",
        "d\u{c}MMMM",
        "d\u{85}MMMM",
        "d\u{2028}MMMM",
        "d\u{2029}MMMM",
        "d 'of\nthe' MMMM",
        "d 'o''\u{2028}'",
    ] {
        assert_eq!(
            DatePattern::read(pattern).map(|read| read.words(DECEMBER_19_2026)),
            Err(DatePatternProblem::HoldsLineBreak),
            "{pattern:?}"
        );
    }
}
