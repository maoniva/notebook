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
