use host_shared::ReplacementsAskedFor;
use host_test::{PlatformReplacementKind, TestSpellChecker};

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
    assert_eq!(suggested("Anothr"), ["Another"]);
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

fn typed(on: &[PlatformReplacementKind], text: &str) -> String {
    let mut checker = TestSpellChecker::default();
    for kind in on {
        checker.switch(*kind, true);
    }
    let asked_for = ReplacementsAskedFor {
        corrected_words: on.contains(&PlatformReplacementKind::CorrectedWords),
        capitals: on.contains(&PlatformReplacementKind::Capitals),
    };
    let mut written = text.to_owned();
    for made in checker
        .replace_typed(text, &(0..text.len()), asked_for)
        .into_iter()
        .rev()
    {
        written.replace_range(made.range, &made.text);
    }
    written
}

#[test]
fn the_test_checker_makes_each_kind_of_replacement_only_while_its_switch_is_on() {
    let text = "omw \"teh\" -- i dosen't...  ";
    let only = |kind| typed(&[kind], text);

    assert_eq!(typed(&[], text), text);
    assert_eq!(
        only(PlatformReplacementKind::TextReplacements),
        "on my way \"teh\" -- i dosen't...  "
    );
    assert_eq!(
        only(PlatformReplacementKind::CorrectedWords),
        "omw \"the\" -- i doesn't...  "
    );
    assert_eq!(
        only(PlatformReplacementKind::Quotes),
        "omw “teh” -- i dosen’t...  "
    );
    assert_eq!(
        only(PlatformReplacementKind::Dashes),
        "omw \"teh\" — i dosen't…  "
    );
    assert_eq!(
        only(PlatformReplacementKind::Capitals),
        "Omw \"teh\" -- I dosen't...  "
    );
    assert_eq!(typed(&[PlatformReplacementKind::FullStops], "hl  "), "hl. ");
}

#[test]
fn the_test_checker_gives_an_opening_quote_after_a_space_or_an_opening_mark_and_a_closing_one_otherwise()
 {
    let quoted = |text| typed(&[PlatformReplacementKind::Quotes], text);

    assert_eq!(quoted("\"a\" (\"b\") 'c' d's"), "“a” (“b”) ‘c’ d’s");
    assert_eq!(quoted("\"'a'\""), "“‘a’”");
}
