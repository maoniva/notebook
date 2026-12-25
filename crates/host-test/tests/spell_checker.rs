use host_test::TestSpellChecker;

#[test]
fn the_test_checker_finds_the_words_of_its_list_and_no_part_of_a_longer_word() {
    let found = |text: &str| -> Vec<String> {
        TestSpellChecker::default()
            .misspelled_words(text)
            .into_iter()
            .map(|word| text[word].to_owned())
            .collect()
    };

    assert_eq!(
        found("Café: teh post, tehn \"recieve\" xqzvk."),
        ["teh", "recieve", "xqzvk"]
    );
    assert_eq!(
        found("It dosen't, it dosen\u{2019}t. Anothr"),
        ["dosen't", "dosen\u{2019}t", "Anothr"]
    );
    assert_eq!(found("Somethign, somethign"), ["Somethign", "somethign"]);
    assert_eq!(found(""), [""; 0]);
}

#[test]
fn the_test_checker_suggests_spellings_with_the_capital_and_the_apostrophe_of_the_word() {
    let suggested = |word| TestSpellChecker::default().suggested_spellings(word);

    assert_eq!(suggested("recieve"), ["receive", "relieve"]);
    assert_eq!(suggested("Somethign"), ["Something"]);
    assert_eq!(suggested("dosen't"), ["doesn't"]);
    assert_eq!(suggested("dosen\u{2019}t"), ["doesn\u{2019}t"]);
    assert_eq!(suggested("xqzvk"), [""; 0]);
}

#[test]
fn the_test_checker_lets_a_word_be_as_it_is_written_once_learned_or_until_the_app_closes_once_ignored()
 {
    let mut checker = TestSpellChecker::default();
    checker.learn("teh".to_owned());
    checker.ignore("anothr".to_owned());

    assert_eq!(
        checker.misspelled_words("teh Teh anothr Teh"),
        [4..7, 15..18]
    );
    assert_eq!(checker.learned_words(), ["teh"]);

    checker.forget_ignored_words();

    assert_eq!(checker.misspelled_words("teh Teh anothr"), [4..7, 8..14]);
}
