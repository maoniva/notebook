use std::sync::mpsc::channel;
use std::time::Duration;

use host_macos::SystemSpellChecker;
use host_shared::PlatformSpellChecker;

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
