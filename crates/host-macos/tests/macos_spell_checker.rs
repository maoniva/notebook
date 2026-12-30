use std::sync::mpsc::channel;
use std::time::Duration;

use host_contract::{CorrectedWords, PlatformReplacement};
use host_macos::SystemSpellChecker;
use host_shared::{PlatformSpellChecker, PlatformSpellingSuggester, ReplacementsAskedFor};
use objc2_foundation::{NSArgumentDomain, NSDictionary, NSString, NSUserDefaults};

#[test]
fn the_systems_checker_names_misspelled_words_by_their_bytes_and_answers_every_text() {
    let mut checker = SystemSpellChecker::default();
    let (answers, answered) = channel();
    let texts = [
        "I recieve teh letter",
        "😀 Café: did you recieve it?",
        "Every word here is right",
        "",
    ];
    for (number, text) in texts.into_iter().enumerate() {
        let answers = answers.clone();
        let found = move |words| answers.send((number, words)).expect("the test waits");
        checker.find_misspelled_words(text.to_owned(), Box::new(found));
    }

    let mut misspelled = Vec::new();
    for _ in texts {
        let (number, words): (usize, Vec<std::ops::Range<usize>>) = answered
            .recv_timeout(Duration::from_secs(20))
            .expect("the checker answers");
        for word in words {
            misspelled.push((number, texts[number][word].to_owned()));
        }
    }
    misspelled.sort();

    assert_eq!(
        misspelled,
        [
            (0, "recieve".to_owned()),
            (0, "teh".to_owned()),
            (1, "recieve".to_owned()),
        ]
    );
}

fn spellings_suggested_after_checking(checked_before: &str, text: &str, word: &str) -> Vec<String> {
    let mut checker = SystemSpellChecker::default();
    let (checked, was_checked) = channel();
    let found = move |_words| checked.send(()).expect("the test waits");
    checker.find_misspelled_words(checked_before.to_owned(), Box::new(found));
    was_checked
        .recv_timeout(Duration::from_secs(20))
        .expect("the checker answers");
    let (answers, answered) = channel();
    let suggested = move |spellings| answers.send(spellings).expect("the test waits");
    let start = text.find(word).expect("the text holds the word");
    checker.suggest_spellings(
        text.to_owned(),
        start..start + word.len(),
        Box::new(suggested),
    );
    answered
        .recv_timeout(Duration::from_secs(20))
        .expect("the checker answers")
}

const ENGLISH: &str = "😀 Did you recieve it?";
const READ_AS_SPANISH: &str = "Jalapeño forgot wrote résumé brûlée a señor.";
const ITALIAN: &str = "Oggi sono andati a scula con i bambini";
const SWEDISH: &str = "Vi såg en gammmal båt på sjön";

#[test]
fn the_systems_checker_suggests_the_right_spelling_first_whatever_language_it_checked_before() {
    for checked_before in [READ_AS_SPANISH, ITALIAN, SWEDISH, ENGLISH] {
        let spellings = spellings_suggested_after_checking(checked_before, ENGLISH, "recieve");

        assert_eq!(
            spellings.first().map(String::as_str),
            Some("receive"),
            "after {checked_before}"
        );
    }
}

#[test]
fn a_mac_that_checks_italian_and_swedish_suggests_their_spellings_after_an_english_text() {
    for (text, word, right) in [(ITALIAN, "scula", "scuola"), (SWEDISH, "gammmal", "gammal")] {
        let spellings = spellings_suggested_after_checking(ENGLISH, text, word);

        assert_eq!(spellings.first().map(String::as_str), Some(right));
    }
}

const TYPING_SWITCHES: [&str; 5] = [
    "NSAutomaticCapitalizationEnabled",
    "NSAutomaticDashSubstitutionEnabled",
    "NSAutomaticPeriodSubstitutionEnabled",
    "NSAutomaticQuoteSubstitutionEnabled",
    "NSAutomaticTextReplacementEnabled",
];

fn turn_typing_switches_for_this_process_alone(on: bool) {
    let on = NSString::from_str(if on { "YES" } else { "NO" });
    let names = TYPING_SWITCHES.map(NSString::from_str);
    let switches = NSDictionary::from_slices(
        &names.each_ref().map(|name| &**name),
        &[&*on; TYPING_SWITCHES.len()],
    );
    // SAFETY: the domain holds strings under string keys, as the arguments of a program do, and its name is a constant
    // string Foundation defines and never frees. The domain lasts as long as the process and is never saved.
    unsafe {
        NSUserDefaults::standardUserDefaults()
            .setVolatileDomain_forName(switches.cast_unchecked(), NSArgumentDomain);
    }
}

fn last_word_typed(text: &str, asked_for: ReplacementsAskedFor) -> String {
    let start = text.trim_end().rfind(' ').map_or(0, |space| space + 1);
    let mut checker = SystemSpellChecker::default();
    let (answers, answered) = channel();
    checker.replace_typed(
        text.to_owned(),
        start..text.len(),
        asked_for,
        Box::new(move |made| answers.send(made).expect("the test waits")),
    );
    let made: Vec<PlatformReplacement> = answered
        .recv_timeout(Duration::from_secs(20))
        .expect("the checker answers");
    let mut written = text.to_owned();
    for replacement in made.into_iter().rev() {
        written.replace_range(replacement.range, &replacement.text);
    }
    written
}

const fn with_capitals(corrected_words: CorrectedWords) -> ReplacementsAskedFor {
    ReplacementsAskedFor {
        corrected_words,
        capitals: true,
    }
}

#[test]
fn the_systems_checker_replaces_the_text_just_typed_and_nothing_before_it() {
    turn_typing_switches_for_this_process_alone(true);
    let all = || CorrectedWords::all();
    let written = [
        ("We saw teh ", all(), "We saw the "),
        (
            "They recieve it. We saw teh ",
            all(),
            "They recieve it. We saw the ",
        ),
        ("We saw teh ", CorrectedWords::NoWord, "We saw teh "),
        (
            "We saw teh/recieve ",
            CorrectedWords::AllBut(vec!["teh".to_owned()]),
            "We saw teh/receive ",
        ),
        ("😀 I \"think\" so -- ", all(), "😀 I \"think\" so — "),
        ("He said \"yes\" ", all(), "He said “yes” "),
        ("It rains. so ", all(), "It rains. So "),
        ("It rains  ", all(), "It rains. "),
        ("see https://a.com/teh ", all(), "see https://a.com/teh "),
    ];

    for (text, corrected_words, expected) in written {
        assert_eq!(
            last_word_typed(text, with_capitals(corrected_words)),
            expected
        );
    }
}

#[test]
fn the_systems_checker_gives_the_english_i_its_capital_and_the_italian_i_none() {
    turn_typing_switches_for_this_process_alone(true);
    let written = [
        ("so i ", "so I "),
        ("so i’m ", "so I’m "),
        ("so i’ll ", "so I’ll "),
        ("(i) ", "(i) "),
        ("We saw (i) ", "We saw (i) "),
        ("We saw (a) ", "We saw (a) "),
        ("We saw [i] ", "We saw [i] "),
        (
            "Oggi sono andati a scuola con i ",
            "Oggi sono andati a scuola con i ",
        ),
    ];

    for (text, expected) in written {
        assert_eq!(
            last_word_typed(text, with_capitals(CorrectedWords::NoWord)),
            expected
        );
        assert_eq!(
            last_word_typed(text, with_capitals(CorrectedWords::all())),
            expected
        );
    }
}

#[test]
fn capitals_are_as_the_app_asks_for_them_whatever_the_systems_switch_says() {
    let without_capitals = || ReplacementsAskedFor {
        corrected_words: CorrectedWords::all(),
        capitals: false,
    };
    for system_switch in [true, false] {
        turn_typing_switches_for_this_process_alone(system_switch);

        assert_eq!(
            last_word_typed("It rains. so ", with_capitals(CorrectedWords::all())),
            "It rains. So "
        );
        assert_eq!(
            last_word_typed("We saw that i ", with_capitals(CorrectedWords::all())),
            "We saw that I "
        );
        assert_eq!(
            last_word_typed("It rains. so ", without_capitals()),
            "It rains. so "
        );
        assert_eq!(
            last_word_typed("We saw that i ", without_capitals()),
            "We saw that i "
        );
        assert_eq!(
            last_word_typed("It rains. teh ", without_capitals()),
            "It rains. the "
        );
        assert_eq!(
            last_word_typed("It rains. We saw teh ", without_capitals()),
            "It rains. We saw the "
        );
        assert_eq!(
            last_word_typed(
                "Oggi sono andati a scuola con i ",
                with_capitals(CorrectedWords::all())
            ),
            "Oggi sono andati a scuola con i "
        );
    }
}
