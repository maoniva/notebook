use notebook_model::IgnoredWords;

fn ignoring(words: &[&str]) -> IgnoredWords {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn words_are_in_the_order_of_their_bytes_each_once_and_none_empty() {
    let words = ignoring(&["recieve", "écrou", "Teh", "", "recieve", "teh"]);

    assert_eq!(
        words.iter().collect::<Vec<_>>(),
        ["Teh", "recieve", "teh", "écrou"]
    );
}

#[test]
fn a_word_with_another_capital_is_another_word() {
    let words = ignoring(&["teh"]);

    assert!(words.holds("teh"));
    assert!(!words.holds("Teh"));
    assert!(!words.holds("tehs"));
}

#[test]
fn ignoring_says_whether_the_word_is_new() {
    let mut words = ignoring(&["teh"]);

    assert!(words.ignore("recieve"));
    assert!(!words.ignore("teh"));
    assert!(!words.ignore(""));
    assert_eq!(words, ignoring(&["recieve", "teh"]));
}

#[test]
fn a_text_holds_an_ignored_word_only_as_a_word_of_its_own() {
    let words = ignoring(&["teh"]);

    for text in ["teh", "teh ", "(teh)", "well-teh.", "tehs teh"] {
        assert!(words.are_in(text), "{text:?} holds teh");
    }
    for text in ["", "Teh ", "tehs ", "eteh", "tehé", "t eh"] {
        assert!(!words.are_in(text), "{text:?} does not hold teh");
    }
}
