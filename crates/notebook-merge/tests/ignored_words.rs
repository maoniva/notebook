use notebook_merge::merge_ignored_words;
use notebook_model::IgnoredWords;

fn ignoring(words: &[&str]) -> IgnoredWords {
    words.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn the_words_of_both_sides_are_kept_each_once_whichever_side_is_the_servers() {
    let here = ignoring(&["recieve", "wierd"]);
    let elsewhere = ignoring(&["Recieve", "wierd"]);

    let every_word = ["Recieve", "recieve", "wierd"];
    let merged = merge_ignored_words(&here, &elsewhere);
    assert_eq!(merged.iter().collect::<Vec<_>>(), every_word);
    let merged = merge_ignored_words(&elsewhere, &here);
    assert_eq!(merged.iter().collect::<Vec<_>>(), every_word);
}

#[test]
fn a_word_one_side_lacks_is_not_taken_from_the_other() {
    let ignored = ignoring(&["recieve"]);

    assert_eq!(merge_ignored_words(&ignored, &ignoring(&[])), ignored);
    assert_eq!(merge_ignored_words(&ignoring(&[]), &ignored), ignored);
}
