use host_test::TestSpellChecker;

#[test]
fn the_test_checker_finds_the_words_of_its_list_and_no_part_of_a_longer_word() {
    let found = |text: &str| -> Vec<String> {
        TestSpellChecker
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
