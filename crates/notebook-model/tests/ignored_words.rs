use notebook_model::IgnoredWords;

fn ignoring(words: &[&str]) -> IgnoredWords {
    words.iter().collect()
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
fn the_words_possibly_written_in_a_text_are_those_whose_letters_stand_in_it() {
    let words = ignoring(&["dosen", "recieve", "teh"]);

    assert_eq!(words.possibly_written_in("teh/dosen't"), ["dosen", "teh"]);
    assert_eq!(words.possibly_written_in("Teh post"), [""; 0]);
}
