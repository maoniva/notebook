use std::sync::mpsc::channel;
use std::time::Duration;

use host_contract::PlatformReplacement;
use host_macos::SystemSpellChecker;
use host_shared::{PlatformMisspelledWordFinder, PlatformSpellChecker, ReplacementsAskedFor};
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

#[test]
fn the_systems_checker_suggests_spellings_and_finds_an_ignored_word_misspelled_no_more() {
    const TEXT: &str = "😀 I recieve teh letter";
    let mut checker = SystemSpellChecker::default();
    let (answers, answered) = channel();
    let suggested = move |spellings| answers.send(spellings).expect("the test waits");
    let word = TEXT.find("recieve").expect("the text holds the word");
    checker.suggest_spellings(TEXT.to_owned(), word..word + 7, Box::new(suggested));
    let spellings: Vec<String> = answered
        .recv_timeout(Duration::from_secs(20))
        .expect("the checker answers");

    checker.ignore_spelling("recieve".to_owned());
    let (answers, answered) = channel();
    let found = move |words| answers.send(words).expect("the test waits");
    checker.find_misspelled_words(TEXT.to_owned(), Box::new(found));
    let misspelled: Vec<&str> = answered
        .recv_timeout(Duration::from_secs(20))
        .expect("the checker answers")
        .into_iter()
        .map(|word: std::ops::Range<usize>| &TEXT[word])
        .collect();

    assert_eq!(spellings.first().map(String::as_str), Some("receive"));
    assert_eq!(misspelled, ["teh"]);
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

const fn with_capitals(corrected_words: bool) -> ReplacementsAskedFor {
    ReplacementsAskedFor {
        corrected_words,
        capitals: true,
    }
}

#[test]
fn the_systems_checker_replaces_the_text_just_typed_and_nothing_before_it() {
    turn_typing_switches_for_this_process_alone(true);
    let written = [
        ("We saw teh ", true, "We saw the "),
        (
            "They recieve it. We saw teh ",
            true,
            "They recieve it. We saw the ",
        ),
        ("We saw teh ", false, "We saw teh "),
        ("😀 I \"think\" so -- ", true, "😀 I \"think\" so — "),
        ("He said \"yes\" ", true, "He said “yes” "),
        ("It rains. so ", true, "It rains. So "),
        ("It rains  ", true, "It rains. "),
        ("see https://a.com/teh ", true, "see https://a.com/teh "),
    ];

    for (text, with_corrected_words, expected) in written {
        assert_eq!(
            last_word_typed(text, with_capitals(with_corrected_words)),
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
        assert_eq!(last_word_typed(text, with_capitals(false)), expected);
        assert_eq!(last_word_typed(text, with_capitals(true)), expected);
    }
}

#[test]
fn capitals_are_as_the_app_asks_for_them_whatever_the_systems_switch_says() {
    let without_capitals = ReplacementsAskedFor {
        corrected_words: true,
        capitals: false,
    };
    for system_switch in [true, false] {
        turn_typing_switches_for_this_process_alone(system_switch);

        assert_eq!(
            last_word_typed("It rains. so ", with_capitals(true)),
            "It rains. So "
        );
        assert_eq!(
            last_word_typed("We saw that i ", with_capitals(true)),
            "We saw that I "
        );
        assert_eq!(
            last_word_typed("It rains. so ", without_capitals),
            "It rains. so "
        );
        assert_eq!(
            last_word_typed("We saw that i ", without_capitals),
            "We saw that i "
        );
        assert_eq!(
            last_word_typed("It rains. We saw teh ", without_capitals),
            "It rains. We saw the "
        );
        assert_eq!(
            last_word_typed("Oggi sono andati a scuola con i ", with_capitals(true)),
            "Oggi sono andati a scuola con i "
        );
    }
}
