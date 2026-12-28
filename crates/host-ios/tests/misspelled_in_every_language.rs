use host_ios::{languages_checked, misspelled_in_every_language, spellings_in_turn};

fn named(languages: &[&str]) -> Vec<String> {
    languages
        .iter()
        .map(|&language| language.to_owned())
        .collect()
}

#[test]
fn a_text_is_checked_in_each_language_the_person_prefers_as_their_region_writes_it() {
    let available = named(&["en_US", "nb_NO", "pt_BR", "ar", "en_GB", "pt_PT"]);

    assert_eq!(
        languages_checked(&named(&["en-GB", "ar", "pt-PT", "en-US"]), &available),
        ["en_GB", "ar", "pt_PT", "en_US"]
    );
}

#[test]
fn a_region_the_checker_lacks_is_checked_as_the_first_it_has_and_a_language_it_lacks_not_at_all() {
    let available = named(&["en_US", "ar", "en_GB"]);

    assert_eq!(
        languages_checked(&named(&["ja-JP", "en-IL", "ar-EG", "en-US"]), &available),
        ["en_US", "ar"]
    );
    assert_eq!(
        languages_checked(&named(&["zh-Hans-US"]), &available),
        [""; 0]
    );
}

#[test]
fn a_word_right_in_any_of_the_languages_is_not_misspelled() {
    let in_english = vec![0..3, 4..8, 13..17];
    let in_german = vec![13..17, 18..25];

    assert_eq!(
        misspelled_in_every_language(&[in_english.clone(), in_german], &[]),
        vec![13..17]
    );
    assert_eq!(
        misspelled_in_every_language(&[in_english], &[]),
        [0..3, 4..8, 13..17]
    );
    assert_eq!(misspelled_in_every_language(&[], &[]), []);
}

#[test]
fn a_word_that_is_part_of_a_link_is_not_misspelled() {
    let words = vec![0..7, 12..23, 24..31, 36..51, 53..57];

    assert_eq!(
        misspelled_in_every_language(&[words], &[8..31, 36..51]),
        [0..7, 53..57]
    );
}

#[test]
fn the_best_spelling_of_each_language_comes_before_the_next_best_of_any_and_each_comes_once() {
    let english = named(&["bush", "buch", "such"]);
    let german = named(&["Buch", "buch"]);

    assert_eq!(
        spellings_in_turn(&[english, german]),
        ["bush", "Buch", "buch", "such"]
    );
    assert_eq!(spellings_in_turn(&[]), Vec::<String>::new());
}
