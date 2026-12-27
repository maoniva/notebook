use std::sync::mpsc::channel;
use std::time::Duration;

use host_contract::{CorrectedWords, PlatformReplacement};
use host_macos::SystemSpellChecker;
use host_shared::{PlatformMisspelledWordFinder, PlatformSpellChecker};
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
fn the_systems_checker_suggests_the_right_spelling_of_a_word_first() {
    const TEXT: &str = "😀 I recieve teh letter";
    let mut checker = SystemSpellChecker::default();
    let (answers, answered) = channel();
    let suggested = move |spellings| answers.send(spellings).expect("the test waits");
    let word = TEXT.find("recieve").expect("the text holds the word");
    checker.suggest_spellings(TEXT.to_owned(), word..word + 7, Box::new(suggested));
    let spellings: Vec<String> = answered
        .recv_timeout(Duration::from_secs(20))
        .expect("the checker answers");

    assert_eq!(spellings.first().map(String::as_str), Some("receive"));
}

const TYPING_SWITCHES: [&str; 5] = [
    "NSAutomaticCapitalizationEnabled",
    "NSAutomaticDashSubstitutionEnabled",
    "NSAutomaticPeriodSubstitutionEnabled",
    "NSAutomaticQuoteSubstitutionEnabled",
    "NSAutomaticTextReplacementEnabled",
];

fn turn_on_typing_switches_for_this_process_alone() {
    let on = NSString::from_str("YES");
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

fn last_word_typed(text: &str, corrected_words: CorrectedWords) -> String {
    let start = text.trim_end().rfind(' ').map_or(0, |space| space + 1);
    let mut checker = SystemSpellChecker::default();
    let (answers, answered) = channel();
    checker.replace_typed(
        text.to_owned(),
        start..text.len(),
        corrected_words,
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

#[test]
fn the_systems_checker_replaces_the_text_just_typed_and_nothing_before_it() {
    turn_on_typing_switches_for_this_process_alone();
    let all = || CorrectedWords::AllBut(Vec::new());
    let written = [
        ("We saw teh ", all(), "We saw the "),
        (
            "They recieve it. We saw teh ",
            all(),
            "They recieve it. We saw the ",
        ),
        ("We saw teh ", CorrectedWords::None, "We saw teh "),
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
        assert_eq!(last_word_typed(text, corrected_words), expected);
    }
}

#[test]
fn the_systems_checker_gives_the_english_i_its_capital_and_the_italian_i_none() {
    turn_on_typing_switches_for_this_process_alone();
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
        assert_eq!(last_word_typed(text, CorrectedWords::None), expected);
        assert_eq!(
            last_word_typed(text, CorrectedWords::AllBut(Vec::new())),
            expected
        );
    }
}
